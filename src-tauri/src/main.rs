#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use std::{env,fs,io::{BufRead,BufReader,Read},os::windows::process::CommandExt,path::{Path,PathBuf},process::{Command,Stdio},sync::{Arc,Mutex},thread,time::Duration};
use base64::{engine::general_purpose::STANDARD,Engine};
use serde_json::{json,Value};
use tauri::{AppHandle,Emitter,State};
const HIDE:u32=0x08000000;
struct Pid(Mutex<Option<u32>>);
fn home()->PathBuf{PathBuf::from(env::var_os("USERPROFILE").unwrap_or_default())}
fn place(var:&str,key:&str,def:PathBuf)->PathBuf{
  if let Some(v)=env::var_os(var){return v.into()}
  read(home().join(".config/scoop/config.json")).and_then(|c|c[key].as_str().map(PathBuf::from)).unwrap_or(def)}
fn root()->PathBuf{place("SCOOP","root_path",home().join("scoop"))}
fn global()->PathBuf{place("SCOOP_GLOBAL","global_path",PathBuf::from(env::var_os("ProgramData").unwrap_or_default()).join("scoop"))}
// current может отсутствовать (NO_JUNCTION): тогда берём самую свежую папку версии
fn current(a:&Path)->Option<PathBuf>{
  let c=a.join("current");if c.join("manifest.json").is_file(){return Some(c)}
  dirs(a.into()).into_iter().map(|x|x.1).filter(|p|p.join("manifest.json").is_file()).max_by_key(|p|p.metadata().and_then(|m|m.modified()).ok())}
fn exe(d:&Path,m:&Value)->Option<PathBuf>{
  let pick=|k:&str|if m[k].is_null(){m["architecture"]["64bit"][k].clone()}else{m[k].clone()};
  let (s,b)=(pick("shortcuts"),pick("bin"));
  let n=s[0][0].as_str().or(b.as_str()).or(b[0].as_str()).or(b[0][0].as_str())?;
  if n.contains("..")||n.contains(':')||!n.to_lowercase().ends_with(".exe"){return None}
  Some(d.join(n))}
fn read(p:PathBuf)->Option<Value>{
  let b=fs::read(p).ok()?;
  let s=if b.starts_with(&[0xff,0xfe]){String::from_utf16_lossy(&b[2..].chunks_exact(2).map(|c|u16::from_le_bytes([c[0],c[1]])).collect::<Vec<_>>())}else{String::from_utf8_lossy(&b).into_owned()};
  serde_json::from_str(s.trim_start_matches('\u{feff}')).ok()}
fn dirs(p:PathBuf)->Vec<(String,PathBuf)>{fs::read_dir(p).into_iter().flatten().flatten().map(|e|(e.file_name().to_string_lossy().into_owned(),e.path())).collect()}
fn valid(s:&str)->bool{!s.is_empty()&&!s.starts_with('-')&&s.chars().all(|c|c.is_ascii_alphanumeric()||"._+-".contains(c))}
fn item(n:&str,b:&str,m:&Value)->Value{json!({"name":n,"bucket":b,"version":m["version"],"description":m["description"],"homepage":m["homepage"]})}
#[tauri::command(async)]
fn scan()->Value{
  let r=root();let mut cat=vec![];let mut inst=vec![];let mut buckets=vec![];
  for(b,p) in dirs(r.join("buckets")){
    let d=if p.join("bucket").is_dir(){p.join("bucket")}else{p};
    for(f,path) in dirs(d){if let Some(n)=f.strip_suffix(".json"){if let Some(m)=read(path){if m["version"].is_string(){cat.push(item(n,&b,&m));}}}}
    buckets.push(b);
  }
  for(base,g) in [(r.clone(),false),(global(),true)]{
    for(n,p) in dirs(base.join("apps")){
      if n=="scoop"||!p.is_dir()||inst.iter().any(|a:&Value|a["name"]==n.as_str()){continue}
      let c=current(&p);
      let man=c.as_ref().and_then(|c|read(c.join("manifest.json")));
      let info=c.as_ref().and_then(|c|read(c.join("install.json"))).unwrap_or_default();
      let mut v=item(&n,info["bucket"].as_str().unwrap_or(""),man.as_ref().unwrap_or(&Value::Null));
      v["global"]=json!(g);v["broken"]=json!(man.is_none());inst.push(v);
    }
  }
  json!({"ok":r.join("apps/scoop/current/bin/scoop.ps1").is_file(),"root":r.to_string_lossy(),"catalog":cat,"installed":inst,"buckets":buckets})
}
fn pump<R:Read+Send+'static>(r:R,app:AppHandle,out:Arc<Mutex<String>>)->thread::JoinHandle<()>{
  thread::spawn(move||{let mut r=BufReader::new(r);let mut b=vec![];
    while r.read_until(b'\n',&mut b).unwrap_or(0)>0{
      let l=String::from_utf8_lossy(&b).trim_end().to_string();b.clear();
      let _=app.emit("log",&l);let mut o=out.lock().unwrap();o.push_str(&l);o.push('\n');}})
}
#[tauri::command(async)]
fn run(app:AppHandle,st:State<Pid>,action:String,name:String,url:String)->Result<String,String>{
  let script=root().join("apps/scoop/current/bin/scoop.ps1");
  let mut c=Command::new("powershell.exe");
  c.args(["-NoProfile","-NonInteractive","-ExecutionPolicy","Bypass"]);
  let named=valid(&name);
  if action=="setup"{
    c.args(["-Command","irm https://get.scoop.sh | iex"]);
  }else{
    c.arg("-File").arg(&script);
    match action.as_str(){
      "install"|"uninstall"|"update" if named&&name!="scoop"=>{c.args([&action,&name]);}
      "refresh"=>{c.arg("update");}
      "status"|"checkup"=>{c.arg(&action);}
      "bucket-add" if named=>{c.args(["bucket","add",&name]);
        if !url.is_empty(){
          if !url.strip_prefix("https://github.com/").map_or(false,|s|s.split('/').all(valid)){return Err("Нужен адрес https://github.com/owner/repo".into())}
          c.arg(&url);}}
      "bucket-rm" if named=>{c.args(["bucket","rm",&name]);}
      _=>return Err("Недопустимая команда".into())
    }
  }
  let mut ch=c.stdout(Stdio::piped()).stderr(Stdio::piped()).stdin(Stdio::null()).creation_flags(HIDE).spawn().map_err(|e|e.to_string())?;
  *st.0.lock().unwrap()=Some(ch.id());
  let out=Arc::new(Mutex::new(String::new()));
  let a=pump(ch.stdout.take().unwrap(),app.clone(),out.clone());
  let b=pump(ch.stderr.take().unwrap(),app,out.clone());
  let s=ch.wait();let _=a.join();let _=b.join();*st.0.lock().unwrap()=None;
  let text=out.lock().unwrap().clone();
  // Scoop может вернуть 0 при ошибке, поэтому проверяем вывод и состояние на диске
  let there=current(&root().join("apps").join(&name)).is_some();
  let bad=!s.map_or(false,|s|s.success())||text.lines().any(|l|l.starts_with("ERROR"))
    ||(action=="install"&&!there)||(action=="uninstall"&&there);
  if bad{Err(text)}else{Ok(text)}
}
#[tauri::command]
fn cancel(st:State<Pid>){if let Some(p)=*st.0.lock().unwrap(){let _=Command::new("taskkill").args(["/T","/F","/PID",&p.to_string()]).creation_flags(HIDE).status();}}
#[tauri::command]
fn launch(name:String)->Result<(),String>{
  if !valid(&name){return Err("Неверное имя".into())}
  let d=current(&root().join("apps").join(&name)).or_else(||current(&global().join("apps").join(&name))).ok_or("Нет манифеста")?;
  let p=exe(&d,&read(d.join("manifest.json")).ok_or("Нет манифеста")?).ok_or("Не нашёл .exe для запуска: вероятно, это консольная утилита")?;
  Command::new(&p).current_dir(p.parent().unwrap_or(&d)).spawn().map(|_|()).map_err(|e|e.to_string())
}
fn mime(b:&[u8])->Option<&'static str>{
  if b.starts_with(b"\x89PNG"){Some("image/png")}else if b.starts_with(&[0,0,1,0]){Some("image/x-icon")}
  else if b.starts_with(&[0xff,0xd8]){Some("image/jpeg")}else if b.starts_with(b"GIF8"){Some("image/gif")}else{None}}
#[tauri::command(async)]
fn icon(name:String,homepage:String)->Option<String>{
  if !valid(&name){return None}
  let dir=PathBuf::from(env::var_os("LOCALAPPDATA")?).join("ScoopGUI/icons");fs::create_dir_all(&dir).ok()?;
  let file=dir.join(&name);
  let ok=|b:Vec<u8>|mime(&b).map(|t|(t,b));
  let mut got=fs::read(&file).ok().and_then(ok);
  if got.is_none(){ // 1) значок самой программы, работает без интернета
    if let Some(d)=current(&root().join("apps").join(&name)){
      if let Some(e)=read(d.join("manifest.json")).and_then(|m|exe(&d,&m)){
        let _=Command::new("powershell.exe").args(["-NoProfile","-NonInteractive","-Command","Add-Type -AssemblyName System.Drawing;[Drawing.Icon]::ExtractAssociatedIcon($env:SG_EXE).ToBitmap().Save($env:SG_OUT,[Drawing.Imaging.ImageFormat]::Png)"])
          .env("SG_EXE",e).env("SG_OUT",&file).creation_flags(HIDE).status();
        got=fs::read(&file).ok().and_then(ok);
  }}}
  if got.is_none(){ // 2) сайт проекта
    let rest=homepage.strip_prefix("https://")?;let mut p=rest.split('/');let host=p.next()?;
    let url=if host=="github.com"{format!("https://github.com/{}.png?size=64",p.next()?)}else{format!("https://{host}/favicon.ico")};
    let mut b=vec![];
    ureq::AgentBuilder::new().timeout(Duration::from_secs(6)).build().get(&url).call().ok()?.into_reader().take(1_000_000).read_to_end(&mut b).ok()?;
    got=ok(b);if let Some((_,b))=&got{let _=fs::write(&file,b);}
  }
  got.map(|(t,b)|format!("data:{t};base64,{}",STANDARD.encode(b)))
}
fn main(){tauri::Builder::default().manage(Pid(Mutex::new(None))).invoke_handler(tauri::generate_handler![scan,run,cancel,launch,icon]).run(tauri::generate_context!()).expect("start failed")}
