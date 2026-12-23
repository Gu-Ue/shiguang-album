package org.shiguang.album;

import android.app.AlertDialog;
import android.widget.*;
import java.util.*;
import java.io.*;
import org.json.*;

/** Persist additions before networking. A stale phone never replaces the desktop's list. */
final class Books {
 final Main m;
 final Vault v;
 private static final String LOCAL="books.pending", DESKTOP="books.desktop", LAST="books.synced";
 Books(Main owner){m=owner;v=m.vault;}

 private JSONObject read(String key){
  try{return new JSONObject(v.pref.getString(key,"{}"));}
  catch(JSONException e){throw new IllegalStateException("相册记录无法读取",e);}
 }
 static void merge(Map<String,Set<String>> out,JSONObject src){
  Iterator<String> keys=src.keys();
  while(keys.hasNext()){
   String title=keys.next();
   Set<String> ids=out.computeIfAbsent(title,k->new LinkedHashSet<>());
   JSONArray a=src.optJSONArray(title);
   if(a!=null)for(int i=0;i<a.length();i++)ids.add(a.optString(i));
  }
 }
 Map<String,Set<String>> all(){
  Map<String,Set<String>> out=new TreeMap<>(java.text.Collator.getInstance(Locale.CHINA));
  if(v.pref.contains(DESKTOP))merge(out,read(DESKTOP));
  else for(Vault.Item x:v.list)if(x.virtualAlbums!=null)for(int i=0;i<x.virtualAlbums.length();i++)
   out.computeIfAbsent(x.virtualAlbums.optString(i),k->new LinkedHashSet<>()).add(x.id);
  merge(out,read(LOCAL));
  return out;
 }
 String status(){
  int n=read(LOCAL).length();
  String last=v.pref.getString(LAST,"");
  return (n>0?n+" 本待同步  ·  ":"")+(last.isEmpty()?"连接电脑后可同步相册":"上次同步 "+last);
 }
 void save(String title,List<String> ids){
  try{
   title=title.trim();
   if(title.isEmpty()||title.length()>64||title.matches(".*[\\p{Cntrl}].*")){m.toast("请输入 1 到 64 个字符的名称");return;}
   synchronized(v.pref){
    JSONObject queue=read(LOCAL);
    LinkedHashSet<String> keys=new LinkedHashSet<>(ids);
    JSONArray prior=queue.optJSONArray(title);
    if(prior!=null)for(int i=0;i<prior.length();i++)keys.add(prior.getString(i));
    queue.put(title,new JSONArray(keys));
    if(!v.pref.edit().putString(LOCAL,queue.toString()).commit())throw new IOException();
   }
   if(m.selection.active)m.stopSelection();
   m.deck.invalidatePage(1);
   m.toast("已保存到「"+title+"」"+(m.online?"":"，等待连接电脑"));
   if(m.online)request(false);
  }catch(Exception e){m.toast("相册保存失败，请检查剩余空间");}
 }
 void create(List<String> ids){
  EditText name=new EditText(m);m.styleInput(name,"相册名称");name.setSingleLine();
  new AlertDialog.Builder(m).setTitle("新建相册").setMessage(ids.isEmpty()?"可以先建空相册，选照片后点「加入相册」。":"加入所选 "+ids.size()+" 项，原件位置不变。")
   .setView(name).setNegativeButton("取消",null).setPositiveButton("新建",(d,i)->save(name.getText().toString(),ids)).show();
 }
 void add(){
  List<String> ids=new ArrayList<>();
  for(Vault.Item x:m.shown)if(m.selection.has(x.tag))ids.add(x.id);
  if(ids.isEmpty()){m.toast("请先选择照片");return;}
  List<String> names=new ArrayList<>(all().keySet());
  names.add(0,"＋ 新建相册");
  new AlertDialog.Builder(m).setTitle("加入相册 · "+ids.size()+" 项").setItems(names.toArray(new String[0]),(d,i)->{
   if(i==0)create(ids);else save(names.get(i),ids);
  }).setNegativeButton("取消",null).show();
 }
 void request(boolean manual){
  if(manual)m.toast("正在同步相册…");
  m.jobs.execute(()->{
   String message;
   try{if(v.token().isEmpty())throw new IOException("请先连接电脑");
    if(manual)v.autoConnect();
    message=exchange(null);
   }catch(Exception ex){message="本机记录已保留，连接电脑后重试";}
   final String result=message;
   if(manual)m.ui(()->m.toast(result));
  });
 }
 void refresh(String job){
  try{exchange(job);}catch(Exception ignored){} // Pending changes survive a disconnected peer or an old desktop.
 }
 String exchange(String job)throws Exception{
  boolean usb=job!=null;
  String path=usb?"sync/"+job+"/books":"books";
  JSONObject res=new JSONObject(new String(v.get(path,16000000),"UTF-8"));
  String waiting;
  synchronized(v.pref){waiting=v.pref.getString(LOCAL,"{}");}
  JSONObject batch=new JSONObject(waiting);
  boolean sent=false;
  if(batch.length()>0&&res.optBoolean("writable")){
   Wireless w=new Wireless(m);
   String host=usb?"127.0.0.1:18769":v.address();
   if(usb||Wireless.local(host)&&w.wifi()){
    if(!w.send(host,path,batch).optBoolean("ok"))throw new IOException("相册同步未完成");
    res=new JSONObject(new String(v.get(path,16000000),"UTF-8"));
    sent=true;
   }
  }
  synchronized(v.pref){
   android.content.SharedPreferences.Editor edit=v.pref.edit().putString(DESKTOP,res.getJSONObject("books").toString())
    .putString(LAST,new java.text.SimpleDateFormat("MM-dd HH:mm",Locale.CHINA).format(new Date()));
   if(sent&&waiting.equals(v.pref.getString(LOCAL,"{}")))edit.remove(LOCAL);
   if(!edit.commit())throw new IOException("本地相册写入失败");
  }
  m.ui(()->m.deck.invalidatePage(1));
  if(read(LOCAL).length()>0)return "已取回电脑相册。请在电脑「连接手机 → Wi-Fi 备份」允许同步相册";
  return "相册已同步 · "+all().size()+" 本";
 }
}
