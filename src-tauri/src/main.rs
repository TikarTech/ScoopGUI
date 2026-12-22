#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use std::{env,fs,io::{BufRead,BufReader,Read},os::windows::process::CommandExt,path::PathBuf,process::{Command,Stdio},sync::{Arc,Mutex},thread};
use serde_json::{json,Value};
use tauri::{AppHandle,Emitter,State};
const HIDE:u32=0x08000000;
struct Pid(Mutex<Option<u32>>);
fn root()->PathBuf{env::var_os("SCOOP").map(PathBuf::from).unwrap_or_else(||PathBuf::from(env::var_os("USERPROFILE").unwrap_or_default()).join("scoop"))}
fn read(p:PathBuf)->Option<Value>{serde_json::from_str(fs::read_to_string(p).ok()?.trim_start_matches('\u{feff}')).ok()}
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
  for(n,p) in dirs(r.join("apps")){
    if n=="scoop"{continue}
    let c=p.join("current");
    if let Some(m)=read(c.join("manifest.json")){
      let i=read(c.join("install.json")).unwrap_or_default();
      inst.push(item(&n,i["bucket"].as_str().unwrap_or(""),&m));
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
  let there=root().join("apps").join(&name).join("current/manifest.json").is_file();
  let bad=!s.map_or(false,|s|s.success())||text.lines().any(|l|l.starts_with("ERROR"))
    ||(action=="install"&&!there)||(action=="uninstall"&&there);
  if bad{Err(text)}else{Ok(text)}
}
#[tauri::command]
fn cancel(st:State<Pid>){if let Some(p)=*st.0.lock().unwrap(){let _=Command::new("taskkill").args(["/T","/F","/PID",&p.to_string()]).creation_flags(HIDE).status();}}
#[tauri::command]
fn launch(name:String)->Result<(),String>{
  if !valid(&name){return Err("Неверное имя".into())}
  let d=root().join("apps").join(&name).join("current");
  let m=read(d.join("manifest.json")).ok_or("Нет манифеста")?;
  let s=if m["shortcuts"].is_array(){&m["shortcuts"]}else{&m["architecture"]["64bit"]["shortcuts"]};
  let exe=s[0][0].as_str().ok_or("У программы нет ярлыка: это консольная утилита")?;
  if exe.contains("..")||exe.contains(':'){return Err("Подозрительный путь".into())}
  let p=d.join(exe);
  Command::new(&p).current_dir(p.parent().unwrap_or(&d)).spawn().map(|_|()).map_err(|e|e.to_string())
}
fn main(){tauri::Builder::default().manage(Pid(Mutex::new(None))).invoke_handler(tauri::generate_handler![scan,run,cancel,launch]).run(tauri::generate_context!()).expect("start failed")}
