package org.shiguang.album;
import android.content.*;
import android.database.Cursor;
import android.graphics.Bitmap;
import android.net.Uri;
import android.os.Build;
import android.provider.MediaStore;
import java.io.*;
import java.security.MessageDigest;
import java.util.*;
import org.json.*;

final class Space {
 final Main m;
 final Vault v;
 volatile boolean stopped;
 final byte[] buffer=new byte[262144];
 final List<Entry> entries=new ArrayList<>();
 static class Entry{
  Uri uri;String name,folder,ext,day;boolean favorite;Vault.Item item;List<Vault.Item> copies;long size,mtime;boolean video;String hash;
 }
 Space(Main a){m=a;v=a.vault;}
 void check()throws InterruptedException{
  if(stopped||Thread.currentThread().isInterrupted())throw new InterruptedException();
 }
 void scan(Uri base,boolean video)throws Exception{
  String where=Build.VERSION.SDK_INT>=30?"is_trashed=0 AND is_pending=0":Build.VERSION.SDK_INT==29?"is_pending=0":null;
  try(Cursor c=m.getContentResolver().query(base,Build.VERSION.SDK_INT>=30?new String[]{"_id","_size","_display_name","relative_path","is_favorite","date_modified"}:new String[]{"_id","_size","_display_name"},where,null,null)){
   if(c==null)throw new IOException("无法读取手机媒体库");
   while(c.moveToNext()){
    Entry a=new Entry();a.uri=ContentUris.withAppendedId(base,c.getLong(0));a.size=c.getLong(1);a.video=video;a.name=c.getString(2);
    a.folder=c.getColumnCount()>3?c.getString(3):"";
    if(a.folder==null)a.folder="";
    a.mtime=c.getColumnCount()>5?c.getLong(5):0;
    a.favorite=c.getColumnCount()>4&&c.getInt(4)!=0;
    int dot=a.name.lastIndexOf('.');
    a.ext=dot<0?"无扩展名":a.name.substring(dot+1).toUpperCase(Locale.ROOT);
    entries.add(a);
   }
  }
 }
 interface CheckProgress {void bytes(int n)throws Exception;}
 String fingerprint(Entry a)throws Exception{return fingerprint(a,null);}
 String fingerprint(Entry a,CheckProgress progress)throws Exception{
  MessageDigest h=MessageDigest.getInstance("SHA-256");
  long length=0;
  try(InputStream in=m.getContentResolver().openInputStream(Build.VERSION.SDK_INT>=29?MediaStore.setRequireOriginal(a.uri):a.uri)){
   for(int n;(n=in.read(buffer))!=-1;){
    check();h.update(buffer,0,n);length+=n;
    if(progress!=null)progress.bytes(n);
   }
  }
  if(length!=a.size)throw new IOException();
  return Vault.hex(h.digest());
 }
 static String gb(long n){return String.format(Locale.CHINA,"%.2f GB",n/1e9);}
 JSONObject get(String path)throws Exception{return new JSONObject(new String(v.get("verify/"+path,4000000),"UTF-8"));}
 long tick;
 void progress(String s){
  if(System.currentTimeMillis()-tick<450)return;
  tick=System.currentTimeMillis();m.ui(()->{if(!stopped)m.spaceStatus.setText(s);});
 }
 String run()throws Exception{
  if(Build.VERSION.SDK_INT>=30)generation=MediaStore.getGeneration(m,"external_primary");
  scan(Build.VERSION.SDK_INT>=29?MediaStore.Images.Media.getContentUri("external_primary"):MediaStore.Images.Media.EXTERNAL_CONTENT_URI,false);
  scan(Build.VERSION.SDK_INT>=29?MediaStore.Video.Media.getContentUri("external_primary"):MediaStore.Video.Media.EXTERNAL_CONTENT_URI,true);
  check();
  m.updateDocs(true);
  JSONObject snapshot=get("start-v2");key=snapshot.getString("key");version=snapshot.getString("version");
  Set<Long> sizes=new HashSet<>();
  for(Vault.Item x:v.list)sizes.add(x.size);
  int i=0,unread=0;
  for(Entry a:entries){
   check();progress("正在核对手机原件  "+(++i)+" / "+entries.size()+"\n电脑同时读取原件，请保持页面打开。");
   if(a.size<=0){unread++;continue;}
   if(!sizes.contains(a.size))continue;
   try{a.hash=fingerprint(a);}catch(InterruptedException e){throw e;}catch(Exception e){unread++;}
  }
  JSONObject hashes;int total;
  while(true){
   check();JSONObject state=get(key);
   if(state.optBoolean("error"))throw new IOException("电脑检查已重置，请重试");
   total=state.getInt("total");hashes=state.optJSONObject("result");
   if(hashes!=null)break;
   progress("正在核对电脑原件  "+state.getInt("done")+" / "+total+"\n完成后会检查手机里的离线预览。");
   Thread.sleep(1600);
  }
  Map<String,List<Vault.Item>> matches=new HashMap<>();
  for(Vault.Item x:v.list){
   String hash=hashes.optString(x.key(),"");
   if(hash.length()==64)matches.computeIfAbsent(hash,k->new ArrayList<>()).add(x);
  }
  StringBuilder excluded=new StringBuilder();
  i=0;int photos=0,videos=0,missing=0;long pictures=0,movies=0;
  for(Entry a:entries){
   check();progress("正在检查离线预览  "+(++i)+" / "+entries.size());
   List<Vault.Item> options=matches.get(a.hash);
   if(options==null){
    if(excluded.length()<280)excluded.append("\n").append(a.name);
    continue;
   }
   boolean good=false;
   for(Vault.Item x:options){
    if(x.video!=a.video||x.size!=a.size)continue;
    Bitmap b=v.thumb(x);
    if(b!=null){b.recycle();a.item=x;a.day=x.date.substring(0,10);a.copies=options;good=true;break;}
   }
   if(!good){missing++;if(excluded.length()<280)excluded.append("\n").append(a.name);continue;}
   candidates.add(a);
   if(blocked(a)){protectedCount++;continue;}
   if(a.video){videos++;movies+=a.size;}else{photos++;pictures+=a.size;}
  }
  check();finished=android.os.SystemClock.elapsedRealtime();
  String stamp=new java.text.SimpleDateFormat("yyyy-MM-dd HH:mm",Locale.CHINA).format(new Date());
  candidates.sort((a,b)->b.day.compareTo(a.day));
  details="检查 "+entries.size()+" 项 · 已核实 "+candidates.size()+" 项\n未匹配 "+(entries.size()-candidates.size()-unread-missing)+" 项 · 读取失败 "+unread+" 项\n缺少预览 "+missing+" 项 · 电脑未校验 "+(total-hashes.length())+" 项"+(excluded.length()>0?"\n\n部分未匹配文件"+excluded:"");
  return "可选 "+gb(pictures+movies)+"   ·   保留 "+protectedCount+" 项\n照片 "+photos+" 张    视频 "+videos+" 个\n"+stamp+"   ·   尚未删除";
 }
 int protectedCount;
 String details;
 final ArrayList<Entry> candidates=new ArrayList<>();
 final ArrayList<Uri> eligible=new ArrayList<>();
 boolean blocked(Entry a){
  if(a.favorite||v.pref.getBoolean("folder."+a.folder,false)||v.pref.getBoolean("ext."+a.ext,false))return true;
  for(Vault.Item x:a.copies)if(m.kept(x)||m.favorite(x)||(!x.video&&!m.docs.has(x.tag)))return true;
  return false;
 }
 boolean choose(Set<Entry> picked){
  eligible.clear();batchSize=0;clipCount=0;
  if(picked.isEmpty()||picked.size()>2000)return false;
  for(Entry a:candidates)if(picked.contains(a)&&!blocked(a)){
   eligible.add(a.uri);batchSize+=a.size;if(a.video)clipCount++;
  }
  if(eligible.size()!=picked.size()){eligible.clear();return false;}
  return true;
 }
 long generation,finished,batchSize;
 int clipCount;
 String key,version;
 boolean current(){
  return Build.VERSION.SDK_INT>=30 && !stopped && finished>0 && !candidates.isEmpty()
    && android.os.SystemClock.elapsedRealtime()-finished<180000
    && m.allowed() && MediaStore.getGeneration(m,"external_primary")==generation;
 }
 void validate()throws Exception{
  if(eligible.isEmpty()||!current())throw new IOException("本次核对已失效，请重新检查");
  m.updateDocs(true);
  HashSet<Uri> selected=new HashSet<>(eligible);
  int verified=0;
  for(Entry a:candidates)if(selected.contains(a.uri)){
   check();
   try{if(!blocked(a)&&a.hash.equals(fingerprint(a)))verified++;}
   catch(InterruptedException e){throw e;}catch(Exception unavailable){}
  }
  VersionKey.check(selected.size(),verified,current());
  VersionKey.check(selected.size(),verified,get("confirm/"+key+"/"+version).optBoolean("ok")&&current());
 }
}
