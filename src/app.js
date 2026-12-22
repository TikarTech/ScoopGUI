const {invoke}=window.__TAURI__.core,$=s=>document.querySelector(s);
const esc=s=>String(s??'').replace(/[&<>"']/g,c=>'&#'+c.charCodeAt(0)+';');
const load=k=>JSON.parse(localStorage.getItem(k)||'[]'),save=(k,v)=>localStorage.setItem(k,JSON.stringify(v));
let D={catalog:[],installed:[],buckets:[]},page='home',sel=null,q='',queue=[],cur=null,log='',upd=[],done=[],fav=load('fav'),hist=load('hist'),shown=[];
const PAGES={home:'Главная',store:'Магазин',lib:'Библиотека',dl:'Загрузки',upd:'Обновления',fav:'Избранное',buckets:'Buckets',hist:'История',set:'Настройки'};
const LABEL={install:'Установка',uninstall:'Удаление',update:'Обновление',refresh:'Обновление источников',status:'Проверка обновлений',setup:'Установка Scoop',checkup:'Проверка Scoop','bucket-add':'Добавление bucket','bucket-rm':'Удаление bucket'};
const inst=n=>D.installed.find(a=>a.name===n),norm=s=>String(s).toLowerCase().replace(/[^a-zа-я0-9]/g,'');
const btn=(act,text,arg='',cls='')=>`<button class="${cls}" data-a="${act}" data-v="${esc(arg)}">${text}</button>`;
function cards(list){shown=list.slice(0,120);return `<div class="grid">${shown.map((a,i)=>{let icon='';try{icon=`<img src="${esc(new URL(a.homepage).origin)}/favicon.ico" loading="lazy" alt="">`}catch{}
 return `<div class="card" data-a="open" data-v="${i}"><div class="art">${icon?'':esc(a.name[0].toUpperCase())}${icon}</div>${esc(a.name)}<br><small>${esc(a.version)}</small></div>`}).join('')}</div>`||''}
function found(list){const n=norm(q);return list.filter(a=>!q||norm(a.name).includes(n)||norm(a.description).includes(n)).sort((a,b)=>(norm(b.name)===n)-(norm(a.name)===n)||a.name.localeCompare(b.name))}
const search=()=>`<input id="q" placeholder="Поиск программ" value="${esc(q)}">`;
function view(){
 if(!D.ok)return `<h1>Scoop GUI</h1><p>Scoop не найден в ${esc(D.root)}. Установка выполнит официальную команду <code>irm https://get.scoop.sh | iex</code>.</p>${btn('setup','Начать','','go')} ${btn('rescan','Я уже настроил Scoop')}<pre>${esc(log)}</pre>`;
 if(sel){const i=inst(sel.name),n=sel.name;return `${btn('back','Назад')}<div class="hero">${esc(n)}</div><div class="row">${i?btn('launch','▶ Запустить',n,'go')+btn('update','Обновить',n)+btn('re','Переустановить',n)+btn('uninstall','Удалить',n):btn('install','Установить',n,'go')}${btn('fav',fav.includes(n)?'★':'☆',n)}</div><p>${esc(sel.description)}</p><p>Версия: ${esc(i?.version??sel.version)}<br>Источник: ${esc(sel.bucket)}<br>Сайт: ${esc(sel.homepage)}</p>`}
 if(page==='home')return `<h2>Установленные</h2>${cards(D.installed.slice(0,12))}`;
 if(page==='store')return search()+cards(found(D.catalog));
 if(page==='lib')return search()+(D.installed.length?cards(found(D.installed)):'<p>Пока пусто. Установите программу из магазина.</p>');
 if(page==='fav')return cards(D.catalog.filter(a=>fav.includes(a.name)));
 if(page==='dl')return `<h2>${cur?esc(LABEL[cur.action]+' '+cur.name):'Нет активных операций'}</h2>${cur?'<div class="bar"></div><p>'+btn('cancel','Отменить')+'</p>':''}<pre>${esc(log)}</pre><h3>В очереди</h3>${queue.map((t,i)=>`<div class="row"><b>${LABEL[t.action]} ${esc(t.name)}</b>${btn('up','↑',i)}${btn('drop','Убрать',i)}</div>`).join('')}<h3>Завершённые</h3>${done.map(t=>`<details><summary>${t.ok?'✓':'✗'} ${LABEL[t.action]} ${esc(t.name)}</summary><pre>${esc(t.log)}</pre></details>`).join('')}`;
 if(page==='upd')return btn('check','Проверить обновления')+(upd.length?btn('all','Обновить всё'):'')+upd.map(u=>`<div class="row"><b>${esc(u[0])}</b>${esc(u[1])} → ${esc(u[2])}${btn('update','Обновить',u[0])}</div>`).join('');
 if(page==='buckets')return ['main','extras','versions','games'].map(b=>`<div class="row"><b>${b}</b>${D.buckets.includes(b)?btn('brm','Удалить',b):btn('badd','Добавить',b)}</div>`).join('')+D.buckets.filter(b=>!['main','extras','versions','games'].includes(b)).map(b=>`<div class="row"><b>${esc(b)}</b>${btn('brm','Удалить',b)}</div>`).join('')+`<h3>Свой bucket с GitHub</h3><input id="bn" placeholder="имя"> <input id="bu" size="40" placeholder="https://github.com/owner/repo"> ${btn('custom','Добавить')}`;
 if(page==='hist')return hist.map(h=>`<div class="row"><b>${h.ok?'✓':'✗'} ${LABEL[h.action]} ${esc(h.name)}</b>${esc(h.date)}</div>`).join('')||'<p>История пуста.</p>';
 return `<p>Расположение Scoop: ${esc(D.root)}</p><p>Версия Scoop GUI 0.1.0</p>${btn('checkup','Проверить Scoop')} ${btn('clear','Очистить историю')}`;
}
function render(){
 $('nav').innerHTML=Object.entries(PAGES).map(([k,v])=>btn('nav',v,k,k===page?'on':'')).join('');
 $('main').innerHTML=view();
 $('footer').innerHTML=cur?`${LABEL[cur.action]} ${esc(cur.name)} (в очереди: ${queue.length})<div class="bar"></div>`:'Управление загрузками';
 const i=$('#q');if(i)i.oninput=()=>{q=i.value;const p=i.selectionStart;render();$('#q').focus();$('#q').setSelectionRange(p,p)};
}
function add(action,name='',url=''){if(queue.concat(cur||[]).some(t=>t.action===action&&t.name===name))return;queue.push({action,name,url});next();render()}
async function next(){
 if(cur||!queue.length)return;cur=queue.shift();log='';render();let ok=true,out;
 try{out=await invoke('run',{action:cur.action,name:cur.name,url:cur.url})}catch(e){ok=false;out=String(e)}
 if(cur.action==='status'&&ok){const l=out.split('\n'),s=l.findIndex(x=>/^\s*-{3,}/.test(x));upd=s<0?[]:l.slice(s+1).map(x=>x.trim().split(/\s+/)).filter(x=>x.length>2)}
 if(cur.action==='update'&&ok)upd=upd.filter(u=>u[0]!==cur.name);
 if(!ok&&cur.then)queue=queue.filter(t=>t!==cur.then);
 done.unshift({...cur,ok,log:out});hist.unshift({action:cur.action,name:cur.name,ok,date:new Date().toLocaleString('ru')});save('hist',hist=hist.slice(0,300));
 cur=null;await rescan();next();
}
async function rescan(){D=await invoke('scan');render()}
const A={nav:v=>{page=v;sel=null;q=''},open:v=>sel=shown[v],back:()=>sel=null,setup:()=>add('setup'),rescan,
 install:v=>add('install',v),update:v=>add('update',v),
 uninstall:v=>ask(`Удалить ${v}? Данные в persist сохранятся.`,()=>add('uninstall',v)),
 re:v=>ask(`Переустановить ${v}?`,()=>{const t={action:'install',name:v,url:''};queue.push({action:'uninstall',name:v,url:'',then:t},t);next()}),
 launch:v=>invoke('launch',{name:v}).catch(e=>ask(e)),
 fav:v=>save('fav',fav=fav.includes(v)?fav.filter(x=>x!==v):[...fav,v]),
 cancel:()=>ask('Прервать операцию? Программа может остаться установленной частично.',()=>invoke('cancel')),
 up:v=>{const i=+v;if(i)[queue[i-1],queue[i]]=[queue[i],queue[i-1]]},drop:v=>{const[t]=queue.splice(+v,1);if(t.then)queue=queue.filter(x=>x!==t.then)},
 check:()=>{add('refresh');add('status')},all:()=>upd.forEach(u=>add('update',u[0])),
 badd:v=>{if(!inst('git'))add('install','git');add('bucket-add',v)},brm:v=>ask(`Удалить bucket ${v}?`,()=>add('bucket-rm',v)),
 custom:()=>{const n=$('#bn').value.trim(),u=$('#bu').value.trim();if(n&&u)ask(`Добавить ${u}? Сторонние манифесты могут выполнять любой код.`,()=>{if(!inst('git'))add('install','git');add('bucket-add',n,u)})},
 checkup:()=>{add('checkup');page='dl'},clear:()=>save('hist',hist=[])};
function ask(text,yes){const d=document.createElement('dialog');d.innerHTML=`<form method="dialog"><p>${esc(text)}</p><button value="n">${yes?'Отмена':'Закрыть'}</button> ${yes?'<button value="y">Продолжить</button>':''}</form>`;document.body.append(d);d.onclose=()=>{if(d.returnValue==='y'){yes();render()}d.remove()};d.showModal()}
document.onclick=e=>{const b=e.target.closest('[data-a]');if(b){A[b.dataset.a](b.dataset.v);render()}};
$('footer').onclick=()=>{page='dl';sel=null;render()};
window.__TAURI__.event.listen('log',e=>{log+=e.payload+'\n';const p=$('main pre');if(p&&(page==='dl'||!D.ok))p.textContent=log});
rescan();
