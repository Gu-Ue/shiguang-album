package org.shiguang.album;

import android.content.*;
import android.net.*;
import android.provider.MediaStore;
import android.os.Build;
import android.widget.*;
import java.io.*;
import java.net.*;
import java.util.*;
import org.json.*;
import javax.net.ssl.HttpsURLConnection;

/** No background service. An enrolled LAN connection and two opt-ins are required. */
final class Wireless {
 final Main m;
 final Vault v;
 private String lease="";
 private long checkedBytes,lastCheck;
 Wireless(Main owner){m=owner;v=m.vault;}

 static boolean local(String host)throws Exception{
  return !host.contains(":")&&android.util.Patterns.IP_ADDRESS.matcher(host).matches()
   &&InetAddress.getByName(host).isSiteLocalAddress()&&!Tunnel.overlay(host);
 }
 boolean wifi(){
  ConnectivityManager cm=m.getSystemService(ConnectivityManager.class);
  NetworkCapabilities nc=cm.getNetworkCapabilities(cm.getActiveNetwork());
  return nc!=null&&nc.hasTransport(NetworkCapabilities.TRANSPORT_WIFI);
 }
 void check(String host)throws Exception{
  if(!m.foreground||!wifi()||!host.equals(v.address())||!local(host)||Thread.interrupted())
   throw new IOException("已暂停，下次在同一 Wi-Fi 下可续传");
 }
 JSONObject post(String host,String path,byte[] data,int length)throws Exception{
  if(path.equals("wake/close")||path.equals("wake/playing")||path.equals("wake/end")){
   if(!host.equals(v.address())||!local(host)&&!Tunnel.overlay(host))throw new IOException("网络已切换");
  }else if(!host.equals("127.0.0.1:18769"))check(host);
  String route=host.contains(":")?host:host+":18765";
  ServerSocket loop=v.tunnel.loop;
  if(host.equals(v.tunnel.host)&&loop!=null&&!loop.isClosed()&&(!v.tunnel.pool.isEmpty()||!v.tunnel.active.isEmpty()))
   route="127.0.0.1:"+loop.getLocalPort();
  HttpsURLConnection c=(HttpsURLConnection)new URL("https://"+route+"/"+path).openConnection(java.net.Proxy.NO_PROXY);
  c.setSSLSocketFactory(v.tls);
  c.setHostnameVerifier((h,s)->{try{return Vault.valid(s.getPeerCertificates()[0]);}catch(Exception e){return false;}});
  c.setInstanceFollowRedirects(false);c.setUseCaches(false);c.setConnectTimeout(4500);c.setReadTimeout(60000);
  c.setRequestProperty("Authorization","Bearer "+v.token());
  if(!lease.isEmpty()&&(path.startsWith("upload/")||path.equals("wake/end")||path.equals("wake/progress")))c.setRequestProperty("X-Album-Lease",lease);
  if(path.startsWith("wake/")){c.setConnectTimeout(2000);c.setReadTimeout(4000);}
  c.setRequestMethod("POST");c.setDoOutput(true);c.setFixedLengthStreamingMode(length);
  try{
   try(OutputStream out=c.getOutputStream()){out.write(data,0,length);}
   int code=c.getResponseCode();
   if(code!=200)throw new IOException(code==403?"电脑点「连接手机 → Wi-Fi 备份」开启接收":"传输未通过，稍后重试，错误码 "+code);
   return new JSONObject(new String(Vault.read(c.getInputStream(),1000000),"UTF-8"));
  }finally{c.disconnect();}
 }
 JSONObject send(String host,String path,Object body)throws Exception{
  byte[] data=body.toString().getBytes("UTF-8");
  return post(host,path,data,data.length);
 }
 JSONObject marks()throws Exception{
  JSONObject out=new JSONObject();
  Map<String,?> prefs=v.pref.getAll();
  for(Vault.Item row:v.list){
   String t=row.tag;
   int bits=(Boolean.TRUE.equals(prefs.get("heart."+t))?1:0)|(Boolean.TRUE.equals(prefs.get("keep."+t))?2:0)
      |(Boolean.TRUE.equals(prefs.get("ordinary."+t))?4:0);
   if(bits!=0)out.put(t,bits);
  }
  return out;
 }
 void restore()throws Exception{
  JSONObject data=new JSONObject(new String(v.get("marks",1000000),"UTF-8"));
  SharedPreferences.Editor e=v.pref.edit();int count=0;
  for(Vault.Item row:v.list){
   String t=row.tag;int bits=data.optInt(t);
   if((bits&1)!=0)e.putBoolean("heart."+t,true);
   if((bits&2)!=0)e.putBoolean("keep."+t,true);
   if((bits&4)!=0&&!v.pref.getBoolean("keep."+t,false)&&(bits&2)==0)e.putBoolean("ordinary."+t,true);
   if(bits!=0)count++;
  }
  if(!e.commit())throw new IOException("手机标记保存失败");
  report("已合并 "+count+" 项标记");
 }
 void report(String s){
  v.pref.edit().putString("wifi.report",s).apply();
  m.ui(()->{if(m.foreground)m.toast(s);});
 }
 void run(boolean automatic){
  String host=v.address();
  try{
   if(automatic&&!v.pref.getBoolean("wifi.auto",false))return;
   if(!wifi()||!local(host)||!m.allowed()||v.token().isEmpty()){
    if(!automatic)report("请用 Wi-Fi 连接本机局域网，允许读取原件后重试");
    return;
   }
   check(host);
   if(!new JSONObject(new String(v.get("upload-status",4096),"UTF-8")).optBoolean("enabled")){
    try{
     lease=send(host,"wake/backup",new JSONObject()).getString("lease");
     if(!lease.matches("[a-f0-9]{32}"))throw new IOException();
    }catch(Exception denied){
     if(!automatic)report("请在电脑开启本次接收，或在「手机唤起」中授权本机发起备份");
     return;
    }
   }
   boolean scoped=!lease.isEmpty();
   lastCheck=android.os.SystemClock.elapsedRealtime();checkedBytes=0;
   Space.CheckProgress progress=scoped?n->{
    checkedBytes+=n;
    long now=android.os.SystemClock.elapsedRealtime();
    if(now-lastCheck>=60000){
     lastCheck=now;
     try{send(host,"wake/progress",new JSONObject().put("bytes",checkedBytes));}
     catch(Exception denied){throw new IllegalStateException("本次接收已结束，重新发起可续传");}
    }
   }:null;
   Space scanner=new Space(m);
   scanner.scan(Build.VERSION.SDK_INT>=29?MediaStore.Images.Media.getContentUri("external_primary"):MediaStore.Images.Media.EXTERNAL_CONTENT_URI,false);
   scanner.scan(Build.VERSION.SDK_INT>=29?MediaStore.Video.Media.getContentUri("external_primary"):MediaStore.Video.Media.EXTERNAL_CONTENT_URI,true);
   Map<String,Space.Entry> unique=new LinkedHashMap<>();
   int skipped=0,added=0,excluded=0;
   report("正在比对手机清单，离开相册将暂停");
   int checked=0,unread=0,resumed=0;
   for(Space.Entry x:scanner.entries){
    if(checked++%25==0){String label="正在核对 "+checked+" / "+scanner.entries.size();m.ui(()->m.note(label));}
    check(host);
    String s=(x.folder+"/"+x.name).toLowerCase(Locale.ROOT);
    if(x.size<=0||!x.ext.matches("JPG|JPEG|JPE|JFIF|TIF|TIFF|PNG|WEBP|GIF|BMP|HEIC|HEIF|DNG|NEF|MP4|MOV|3GP|3GPP|3G2|3GP2|3GPP2|MKV|AVI|M4V|WEBM|MPG|MPEG|TS")
     ||v.pref.getBoolean("wifi.noShots",true)&&PhotoFilter.screen(x.name,x.folder.replaceAll("/+$",""))
     ||v.pref.getBoolean("wifi.noChat",true)&&s.matches(".*(wechat|weixin|micromsg|mmexport|微信).*")){excluded++;continue;}
    try{x.hash=scanner.fingerprint(x,progress);unique.put(x.hash,x);}
    catch(IOException|SecurityException ex){unread++;}
   }
   List<Space.Entry> list=new ArrayList<>(unique.values());
   byte[] buf=new byte[1048576];
   for(int i=0;i<list.size();i+=500){
    List<Space.Entry> batch=list.subList(i,Math.min(i+500,list.size()));
    JSONArray manifest=new JSONArray();
    for(Space.Entry x:batch)manifest.put(new JSONArray().put(x.hash).put(x.size));
    JSONObject plan=send(host,"upload/plan",manifest);
    for(Space.Entry x:batch){
     long pos=plan.getLong(x.hash);
     if(pos<0){excluded++;continue;}
     if(pos==x.size){skipped++;continue;}
     if(pos>x.size)throw new IOException("断点异常");
     if(pos>0)resumed++;
     try(InputStream raw=m.getContentResolver().openInputStream(Build.VERSION.SDK_INT>=29?MediaStore.setRequireOriginal(x.uri):x.uri);
         DataInputStream in=new DataInputStream(raw)){
      for(long left=pos;left>0;){
       long n=in.skip(left);
       if(n<=0){in.readByte();n=1;}
       left-=n;
      }
      while(pos<x.size){
       check(host);
       String label=(pos>0?"继续上传":"正在上传")+"  "+(pos*100/x.size)+"%  已校验 "+added+" 项";
       m.ui(()->m.note(label));
       int n=(int)Math.min(buf.length,x.size-pos);
       in.readFully(buf,0,n);
       String path="upload/chunk/"+x.hash+"/"+x.size+"/"+pos+"/."+x.ext.toLowerCase(Locale.ROOT)+"/"+x.mtime+"/"+URLEncoder.encode(x.name,"UTF-8");
       JSONObject response=post(host,path,buf,n);
       pos+=n;
       if(response.getLong("offset")!=pos||pos==x.size&&!x.hash.equals(response.optString("verified")))
        throw new IOException("电脑校验未通过");
      }
     }
     added++;
    }
   }
   if(!m.foreground)throw new IOException("下次打开相册后继续");
   send(host,"upload/finish",new JSONObject());
   lease="";
   m.ui(()->m.note("电脑已校验，正在更新预览…"));
   try{v.sync((a,b)->m.ui(()->m.note("已校验，更新预览 "+a+" / "+b)));}catch(Exception ex){
    report("电脑已校验新增 "+added+" 项，预览未同步，请在管理中更新预览。手机原件保留。");return;
   }
   try{m.updateDocs(true);m.loadAreas(true);m.loadPeople(v.people());}catch(Exception ignored){}
   if(!scoped)send(host,"upload/marks",marks());
   new Books(m).refresh(null);
   m.ui(()->{if(!m.selection.active&&m.viewer==null){m.clearPreviews();m.filter();}});
   if(unread==0)m.ui(()->m.synced(m.head));
   report("电脑校验新增 "+added+" 项，续传 "+resumed+" 项，已有 "+skipped+" 项，排除 "+excluded+" 项。"+(unread>0?"未能读取 "+unread+" 项。":"")+"手机原件保留，清理前请另做备份并重新核对。");
  }catch(Exception e){report("上传暂停，可续传。"+m.reason(e));}
  finally{
   if(!lease.isEmpty()){
    try{send(host,"wake/end",new JSONObject());}catch(Exception ignored){}
    lease="";
   }
  }
 }
 void schedule(boolean auto){
  if(m.busy||m.checking||!m.foreground){if(!auto)m.toast("请等待连接检查结束，再点立即上传");return;}
  if(auto&&!v.pref.getBoolean("wifi.auto",false))return;
  if(!m.allowed()){if(!auto)m.requestPermissions(m.permissions(),83);return;}
  m.busy=true;
  m.jobs.execute(()->{try{run(auto);}finally{m.ui(()->{m.busy=false;m.note("");});}});
 }
 private boolean binding;
 CheckBox option(LinearLayout body,String key,String title){
  CheckBox box=Prompt.check(m);box.setText(title);box.setTextColor(m.fg);

  box.setOnCheckedChangeListener((b,on)->{
   if(!binding)v.pref.edit().putBoolean(key,on).apply();
  });body.addView(box);return box;
 }
 // Keep just this frequently reopened form for the active window. The confirmation
 // has fixed text and never remembers the result of a prior choice. Re-read every value before display.
 void dialog(){
  if(m.backupPanel==null)m.backupPanel=new Panel();
  m.backupPanel.show();
 }
 final class Panel{
  final CheckBox auto,shots,chat;
  final TextView status;
  final PromptCard window;
  PromptCard confirmation;
  Panel(){
   LinearLayout body=m.row(true);m.pad(body,18,4);
   Prompt.line(m,body,"电脑可开启本次接收，或在「手机唤起」中授权本机发起备份。每次最长 30 分钟，仅前台 Wi-Fi 上传，保留手机原件。",m.muted,false);
   LinearLayout settings=Prompt.group(m,body);
   auto=option(settings,"wifi.auto","连接本地 Wi-Fi 后打开相册自动上传");
   Prompt.groupGap(m,settings);
   shots=option(settings,"wifi.noShots","排除截屏");
   chat=option(settings,"wifi.noChat","排除微信图片");
   LinearLayout report=Prompt.group(m,body);
   Prompt.line(m,report,"上传记录",m.fg,true);
   status=Prompt.line(m,report,"",m.green,false);
   window=new PromptCard(m,"无线增量备份",body,"恢复标记",this::confirmRestore,"关闭","立即上传",()->{m.activeCard.dismiss();schedule(false);});
  }
  void confirmRestore(){
   if(confirmation==null){
    LinearLayout body=m.row(true);m.pad(body,18,6);
    Prompt.line(m,body,"会恢复收藏、保留和普通照片例外。\n\n普通照片例外会影响证件保护，请核实来源。",m.fg,false);
    confirmation=new PromptCard(m,"合并电脑保存的手机标记？",body,null,null,"取消","合并",()->{
     confirmation.dismiss();
     m.jobs.execute(()->{
      try{restore();m.ui(m::filter);}catch(Exception e){report("请连接电脑并同步预览");}
     });
    });
   }
   confirmation.show();
  }
  void show(){
   if(m.activeCard!=null)return;
   bind();window.show();
  }
  void bind(){
   binding=true;
   auto.setChecked(v.pref.getBoolean("wifi.auto",false));
   shots.setChecked(v.pref.getBoolean("wifi.noShots",true));
   chat.setChecked(v.pref.getBoolean("wifi.noChat",true));
   binding=false;
   status.setText(v.pref.getString("wifi.report","尚未上传"));
  }
 }
}
