'use strict';
const $ = id => document.getElementById(id);
const root = document.documentElement;
const dialog = document.querySelector('dialog');
const paths = {
  photos:'M3 3H21V21H3Z M3 16L9 10L15 16L18 13L21 16 M16 7h.5',
  albums:'M3 7H21V21H3Z M6 3H18 M7 11H13',
  heart:'M12 21L3 12C-2 4 8 0 12 7C16 0 26 4 21 12Z',
  search:'M17 17L22 22 M18 10A8 8 0 1 1 2 10A8 8 0 1 1 18 10',
  sun:'M12 1V3 M12 21V23 M1 12H3 M21 12H23 M4 4L6 6 M18 18L20 20 M20 4L18 6 M6 18L4 20 M17 12A5 5 0 1 1 7 12A5 5 0 1 1 17 12',
  moon:'M21 14A10 10 0 0 1 10 3A9.5 9.5 0 1 0 21 14Z',
  close:'M5 5L19 19 M19 5L5 19',prev:'M15 4L7 12L15 20',next:'M9 4L17 12L9 20'
};
const icon = key => '<svg aria-hidden="true" viewBox="0 0 24 24"><path d="'+paths[key]+'"/></svg>';
const names = ['雪山倒影','湖边红枫','蓝湖木船','山间古塔','海浪沙滩','白色灯塔','海边公路','日落帆船',
  '星空露营','林间瀑布','阳光花田','雪山木屋','雨夜霓虹','老街灯笼','窗边咖啡','春日樱花'];
const albums = ['湖畔秋色','沿海公路','山间露营','街巷漫步'];
const places = ['云湖','白沙湾','星野','花见街'];
const all = names.map((name,id)=>{
  const group = Math.floor(id/4);
  return {id,name,group,date:'2025-10-'+(18-group),src:'images/'+id+'.jpg'};
});
const likes = new Set([0,7,8,14]);
const titles = ['全部照片','我的相册','个人收藏'];
let tab=0, album=null, columns=4, visible=[], slides=[], pos=0, timer=null;
let zoom=1, turn=0, mirror=false;
const nav = document.querySelector('nav');
['photos','albums','heart'].forEach((key,i)=>{
  const b=document.createElement('button');
  b.innerHTML=icon(key)+titles[i];
  b.onclick=()=>navigate(i);
  nav.append(b);
});
function navigate(i,group=null){
  tab=i;
  album=group;
  $('search').value='';
  render();
  window.scrollTo(0,0);
}
function theme(classic,light){
  root.classList.toggle('classic',classic);
  root.classList.toggle('light',light);
  $('classic').setAttribute('aria-pressed',classic);
  $('aurora').setAttribute('aria-pressed',!classic);
  $('light').innerHTML=icon(light?'moon':'sun');
  $('light').title=light?'切换深色':'切换浅色';
}
$('aurora').onclick=()=>theme(false,false);
$('classic').onclick=()=>theme(true,true);
$('light').onclick=()=>theme(root.classList.contains('classic'),!root.classList.contains('light'));
theme(location.hash==='#classic',location.hash==='#classic');
$('glass').innerHTML=icon('search');
$('search').oninput=render;
$('cols').onclick=()=>{
  columns=({4:3,3:2,2:5,5:4})[columns];
  render();
};
function render(){
  [...nav.children].forEach((b,i)=>b.setAttribute('aria-pressed',i===tab));
  const query=$('search').value.trim().split(/\s+/);
  visible=all.filter(p=>(tab!==2||likes.has(p.id))&&(album===null||p.group===album)&&
    query.every(q=>[p.name,p.date,places[p.group],albums[p.group]].join(' ').includes(q)));
  const covers=tab===1&&album===null;
  document.querySelector('h1').textContent=album===null?titles[tab]:albums[album];
  $('summary').textContent='体验版 · '+visible.length+' 张示例图 · 刷新后重置';
  $('cols').textContent=columns+' 列';
  $('play').disabled=!visible.length;
  const grid=$('grid');
  grid.replaceChildren();
  grid.style.setProperty('--cols',columns);
  if(album!==null){
    const back=document.createElement('button');
    back.textContent='‹ 返回相册';
    back.onclick=()=>navigate(1);
    grid.append(back);
  }
  function row(){
    const r=document.createElement('div');
    r.className='row';
    grid.append(r);
    return r;
  }
  const coversRow=covers&&row();
  albums.forEach((title,g)=>{
    const items=visible.filter(p=>p.group===g);
    if(!items.length)return;
    if(!covers){
      const h=document.createElement('h2');
      h.innerHTML='2025年10月'+(18-g)+'日<span>'+places[g]+'</span>';
      grid.append(h);
    }
    const target=coversRow||row();
    (covers?items.slice(0,1):items).forEach(p=>{
      const tile=document.createElement('button');
      tile.className='tile';
      tile.id='tile'+p.id;
      tile.innerHTML='<img src="'+p.src+'" alt="'+p.name+'">'+(covers?'<strong>'+title+' · '+items.length+'</strong>':likes.has(p.id)?icon('heart'):'');
      tile.onclick=()=>covers?navigate(1,g):openPhoto(p);
      target.append(tile);
    });
  });
  if(!visible.length){
    const clear=document.createElement('button');
    clear.textContent='没有匹配的照片 · 查看全部';
    clear.onclick=()=>navigate(0);
    grid.append(clear);
  }
}
function transform(scale=zoom){
  zoom=Math.max(.5,Math.min(3,scale));
  $('large').style.transform='scale('+zoom+') scaleX('+(mirror?-1:1)+') rotate('+turn+'deg)';
  $('reset').textContent=Math.round(zoom*100)+'%';
}
function show(delta=0){
  pos=(pos+delta+slides.length)%slides.length;
  const p=slides[pos];
  $('large').src=p.src;
  $('large').alt=p.name;
  $('counter').textContent=(pos+1)+' / '+slides.length;
  $('caption').textContent=[p.name,places[p.group],p.date].join(' · ');
  $('like').setAttribute('aria-pressed',likes.has(p.id));
  turn=0;mirror=false;transform(1);
}
function play(on){
  clearInterval(timer);
  timer=on?setInterval(()=>show(1),3500):null;
  $('pause').textContent=on?'暂停':'播放';
}
function openPhoto(photo,auto=false){
  slides=visible.slice();
  pos=slides.indexOf(photo);
  show();play(auto);
  dialog.showModal();
}
$('play').onclick=()=>openPhoto(visible[0],true);
$('pause').onclick=()=>play(!timer);
$('like').innerHTML=icon('heart');
$('like').onclick=()=>{
  const id=slides[pos].id;
  if(likes.has(id))likes.delete(id);else likes.add(id);
  $('like').setAttribute('aria-pressed',likes.has(id));
};
for(const key of ['prev','next','close'])$(key).innerHTML=icon(key);
$('prev').onclick=()=>show(-1);
$('next').onclick=()=>show(1);
$('close').onclick=()=>dialog.close();
dialog.onclose=()=>{
  play(false);render();
  const tile=$('tile'+slides[pos].id);
  if(!tile)return;
  tile.focus({preventScroll:true});
  tile.scrollIntoView({block:'nearest'});
  tile.classList.add('mark');
  setTimeout(()=>tile.classList.remove('mark'),1000);
};
$('rotate').onclick=()=>{turn+=90;transform()};
$('flip').onclick=()=>{mirror=!mirror;transform()};
$('in').onclick=()=>transform(zoom*1.2);
$('out').onclick=()=>transform(zoom/1.2);
$('reset').onclick=()=>{turn=0;mirror=false;transform(1)};
dialog.onkeydown=e=>{
  const key=({ArrowRight:'next',ArrowLeft:'prev',ArrowUp:'in',ArrowDown:'out'})[e.key];
  if(key){e.preventDefault();$(key).click()}
};
const stage=document.querySelector('.stage');
stage.onwheel=e=>{e.preventDefault();transform(zoom*(e.deltaY>0?1/1.2:1.2))};
let start;
stage.ontouchstart=e=>{start=e.touches.length===1?e.touches[0]:null};
stage.ontouchend=e=>{
  if(!start)return;
  const end=e.changedTouches[0], dx=end.clientX-start.clientX;
  if(Math.abs(dx)>42&&Math.abs(dx)>Math.abs(end.clientY-start.clientY))show(dx<0?1:-1);
  start=null;
};
render();
