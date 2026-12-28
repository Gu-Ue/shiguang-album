package org.shiguang.album;

import android.app.AlertDialog;
import android.content.*;
import android.content.pm.*;
import android.net.Uri;
import android.os.Build;
import android.provider.Settings;
import android.widget.LinearLayout;
import android.widget.TextView;
import java.io.*;
import java.security.MessageDigest;
import java.util.*;
import javax.net.ssl.HttpsURLConnection;
import org.json.JSONObject;

/** An offer is advisory. Download and installation each require a user gesture. */
final class AppUpdate {
 static final int LIMIT=16*1024*1024, SETTINGS=187;
 static final String MIME="application/vnd.android.package-archive";
 final Main m;
 final PackageInfo installed;
 final Runnable poll=this::poll;
 TextView status;
 boolean checking,downloading,verifying;
 static final long CACHE_MS=3600000L;
 static final String CACHE_KEY="update.ready",SEEN_KEY="update.seen";
 String readyPeer="";
 int progress;
 String seen="";
 Release available;
 File ready;
 AlertDialog prompt;

 static final class Release {
  final int code,size;
  final String version,sha,offer;
  static int number(JSONObject j,String name,int max)throws IOException{
   Object n=j.opt(name);
   if(n instanceof Integer||n instanceof Long){
    long value=((Number)n).longValue();
    if(value>0&&value<=max)return (int)value;
   }
   throw new IOException("更新信息格式不正确");
  }
  Release(JSONObject j,String pkg)throws Exception{
   code=number(j,"code",2100000000);size=number(j,"size",LIMIT);
   version=j.getString("version");sha=j.getString("sha256");offer=j.optString("offer","");
   if(!pkg.equals(j.getString("package"))||!Pin.VALUE.equals(j.getString("pin"))
      ||code<=0||size<=0||size>LIMIT||!sha.matches("[a-f0-9]{64}")
      ||!version.matches("[0-9]{1,6}(\\.[0-9]{1,6}){2}")||!offer.matches("([a-f0-9]{24})?"))
    throw new IOException("更新信息不匹配，请检查电脑上的安装包");
  }
 }
 static int flags(){return Build.VERSION.SDK_INT>=28?PackageManager.GET_SIGNING_CERTIFICATES:PackageManager.GET_SIGNATURES;}
 static long version(PackageInfo p){return Build.VERSION.SDK_INT>=28?p.getLongVersionCode():p.versionCode;}
 static Signature[] signatures(PackageInfo p){
  if(Build.VERSION.SDK_INT<28)return p.signatures;
  return p.signingInfo==null?null:p.signingInfo.getApkContentsSigners();
 }
 static boolean matches(PackageInfo installed,PackageInfo candidate,Release r){
  if(installed==null||candidate==null||!installed.packageName.equals(candidate.packageName)||candidate.applicationInfo==null||
    (candidate.applicationInfo.flags&ApplicationInfo.FLAG_TEST_ONLY)!=0||
    version(candidate)!=r.code||version(installed)>=r.code||!r.version.equals(candidate.versionName))return false;
  Signature[] a=signatures(installed),b=signatures(candidate);
  return a!=null&&b!=null&&a.length==1&&b.length==1&&a[0].equals(b[0]);
 }
 AppUpdate(Main owner){
  m=owner;
  try{installed=m.getPackageManager().getPackageInfo(m.getPackageName(),flags());}
  catch(PackageManager.NameNotFoundException e){throw new IllegalStateException(e);}
  seen=m.vault.pref.getString(SEEN_KEY,"");
  restore();
  File[] stale=folder(m).listFiles();
  if(stale!=null)for(File f:stale)if(f.getName().matches("[a-f0-9-]{36}\\.apk")&&
    !fresh(f))f.delete();
 }
 static boolean fresh(File file){
  long age=System.currentTimeMillis()-file.lastModified();
  return age>=0&&age<=CACHE_MS&&file.isFile();
 }
 String peer(){
  String token=m.vault.token();
  return token.isEmpty()?"":Wake.label(token);
 }
 // Keep only the private cache reference and release identity, never the pairing token.
 void remember(File file,Release r){
  ready=file;available=r;readyPeer=peer();
  if(!r.offer.isEmpty())seen=r.offer;
  try{
   JSONObject j=new JSONObject().put("package",m.getPackageName()).put("pin",Pin.VALUE)
    .put("code",r.code).put("size",r.size).put("version",r.version).put("sha256",r.sha)
    .put("offer",r.offer).put("file",file.getName()).put("peer",readyPeer);
   m.vault.pref.edit().putString(CACHE_KEY,j.toString()).putString(SEEN_KEY,seen).apply();
  }catch(org.json.JSONException ignored){m.vault.pref.edit().remove(CACHE_KEY).apply();}
 }
 void restore(){
  String value=m.vault.pref.getString(CACHE_KEY,"");
  if(value.isEmpty())return;
  try{
   JSONObject j=new JSONObject(value);
   Release r=new Release(j,m.getPackageName());
   String name=j.getString("file");
   if(!name.matches("[a-f0-9-]{36}\\.apk"))throw new IOException();
   ready=new File(folder(m),name);readyPeer=j.getString("peer");available=r;
   if(validReady())return;
  }catch(Exception ignored){}
  forget();
 }
 boolean validReady(){
  return ready!=null&&available!=null&&available.code>version(installed)&&fresh(ready)
   &&ready.length()==available.size&&!readyPeer.isEmpty()&&readyPeer.equals(peer());
 }
 void forget(){
  if(ready!=null)ready.delete();
  ready=null;available=null;readyPeer="";
  m.vault.pref.edit().remove(CACHE_KEY).apply();
 }
 boolean requireReady(){
  if(validReady())return true;
  forget();refresh();m.toast("安装包已失效，请重新检查更新");return false;
 }
 boolean canPrompt(){
  return m.foreground&&m.deck!=null&&m.deck.current()==4&&m.guide==null&&!m.busy&&m.activeCard==null
   &&m.sectionDialog==null&&m.hasWindowFocus()&&(prompt==null||!prompt.isShowing());
 }
 static File folder(Context c){return new File(c.getCacheDir(),"app-update");}
 void addRow(LinearLayout group){
  LinearLayout row=Ui.row(m,group,"down","应用更新",installed.versionName==null?"检查新版":"当前版本 "+installed.versionName,this::manual);
  row.setTag("appUpdate");
  status=(TextView)((LinearLayout)row.getChildAt(1)).getChildAt(1);
  refresh();
 }
 void refresh(){
  if(status==null)return;
  status.setText(verifying?"正在校验安装包":downloading?"正在下载 "+progress+"%":checking?"检查中":available==null?
    "当前版本 "+installed.versionName:(ready==null?"发现新版 ":"待安装 ")+available.version);
 }
 void schedule(){
  m.handler.removeCallbacks(poll);
  if(m.foreground&&m.deck!=null&&m.deck.current()==4)m.handler.postDelayed(poll,450);
 }
 void stop(){m.handler.removeCallbacks(poll);}
 void poll(){
  if(!m.foreground||m.deck.current()!=4)return;
  m.handler.postDelayed(poll,15000);
  if(!canPrompt()||verifying||
     m.vault.token().isEmpty()||m.vault.wake.disconnected||checking||downloading)return;
  check(false);
 }
 void manual(){
  if(verifying)return;
  if(downloading){m.toast("正在下载安装包");return;}
  if(ready!=null){
   if(validReady()){installPrompt();return;}
   forget();refresh();
  }
  if(m.vault.token().isEmpty()){m.toast("请先连接电脑并完成配对");return;}
  if(checking){m.toast("正在检查更新");return;}
  check(true);
 }
 void check(boolean manual){
  final String requestedBy=peer();
  checking=true;if(manual)refresh();
  m.media.execute(()->{
   try{
    JSONObject j=new JSONObject(new String(m.vault.get(manual?"app-update/check":"app-update/notice",4096),"UTF-8"));
    Release r=j.optBoolean("available")?new Release(j,m.getPackageName()):null;
    m.ui(()->{
     checking=false;
     if(requestedBy.isEmpty()||!requestedBy.equals(peer())||verifying||downloading){refresh();return;}
     if(r!=null&&r.code>version(installed)){
      if(ready!=null&&(!validReady()||!r.sha.equals(available.sha)||r.code!=available.code||
         r.size!=available.size||!r.version.equals(available.version)))forget();
      available=r;
      if(canPrompt()&&
        (manual||!r.offer.isEmpty()&&!seen.equals(r.offer))){
       if(!r.offer.isEmpty()){
        seen=r.offer;m.vault.pref.edit().putString(SEEN_KEY,seen).apply();
       }
       if(ready!=null)installPrompt();else offer(r);
      }
     }else if(manual){forget();m.toast("已是最新版");}
     refresh();
    });
   }catch(Exception e){m.ui(()->{checking=false;refresh();if(manual&&m.foreground)m.toast(error(e));});}
  });
 }
 String error(Exception e){
  if(e instanceof IOException&&e.getMessage()!=null&&e.getMessage().matches("(?s)^[\\u4e00-\\u9fa5].*"))return e.getMessage();
  return "更新未完成，请检查电脑连接后重试";
 }
 void offer(Release r){
  prompt=new Prompt(m).setTitle("发现新版本 "+r.version)
   .setMessage("当前版本 "+installed.versionName+"\n从已配对电脑下载 "+String.format(Locale.US,"%.1f MB",r.size/1048576.0))
   .setPositiveButton("下载",(d,i)->download(r)).setNegativeButton("稍后",null).show();
 }
 static void copy(InputStream in,File dest,Release r)throws Exception{
  copy(in,dest,r,null);
 }
 static void copy(InputStream in,File dest,Release r,java.util.function.IntConsumer onPercent)throws Exception{
  try(OutputStream out=new FileOutputStream(dest)){
   verifyBytes(in,out,r,onPercent);
  }catch(Exception e){dest.delete();throw e;}
 }
 static void verifyBytes(InputStream in,OutputStream out,Release r,java.util.function.IntConsumer onPercent)throws Exception{
   MessageDigest digest=MessageDigest.getInstance("SHA-256");
   int next=5;
   int total=0,n;byte[] block=new byte[32768];
   while((n=in.read(block))!=-1){
    total+=n;if(total>r.size)throw new IOException("安装包大小不符");
    if(out!=null)out.write(block,0,n);
    digest.update(block,0,n);
    int pct=total*100/r.size;
    if(onPercent!=null&&pct>=next){onPercent.accept(pct);next=pct+5;}
   }
   if(total!=r.size||!Vault.hex(digest.digest()).equals(r.sha))throw new IOException("安装包校验失败，请重新下载");
 }
 void download(Release r){
  if(downloading||verifying)return;
  final String token=m.vault.token();
  if(token.isEmpty()){m.toast("请先连接电脑并完成配对");return;}
  progress=0;downloading=true;refresh();
  m.media.execute(()->{
   File dir=folder(m);dir.mkdirs();
   File out=new File(dir,UUID.randomUUID()+".apk");
   try{
    HttpsURLConnection c=m.vault.request(m.vault.address(),"app-update/"+r.sha,token,null,-1,-1);
    try(InputStream in=c.getInputStream()){
     if(c.getContentLengthLong()!=r.size||!MIME.equals(c.getContentType()))throw new IOException("安装包信息已变，请重新检查");
     copy(in,out,r,pct->m.ui(()->{progress=pct;refresh();}));
    }finally{c.disconnect();}
    PackageInfo candidate=m.getPackageManager().getPackageArchiveInfo(out.getPath(),flags());
    if(!matches(installed,candidate,r))throw new IOException("安装包版本或签名不符，已停止安装");
    m.ui(()->{
     downloading=false;
     if(!token.equals(m.vault.token())){out.delete();forget();refresh();return;}
     remember(out,r);refresh();
     if(canPrompt())installPrompt();
    });
   }catch(Exception e){out.delete();m.ui(()->{downloading=false;refresh();if(m.foreground)m.toast(error(e));});}
  });
 }
 void installPrompt(){
  if(verifying||!requireReady()||prompt!=null&&prompt.isShowing())return;
  boolean allowed=m.getPackageManager().canRequestPackageInstalls();
  prompt=new Prompt(m).setTitle("已下载 "+available.version)
    .setMessage(allowed?"安装包已校验。更新时会保留相册和设置。":"安装包已校验。请在系统设置中允许此应用安装更新，返回后再确认安装。")
    .setPositiveButton(allowed?"安装更新":"去设置",(d,i)->{
     try{
      if(allowed)install();
      else m.startActivityForResult(new Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,Uri.parse("package:"+m.getPackageName())),SETTINGS);
     }catch(RuntimeException e){m.toast("系统未能打开安装页面，请检查应用安装权限");}
    }).setNegativeButton("稍后",null).show();
 }
 void install(){
  if(verifying||!requireReady())return;
  final File file=ready;
  final Release release=available;
  verifying=true;refresh();
  m.media.execute(()->{
   try(InputStream input=new FileInputStream(file)){
    verifyBytes(input,null,release,null);
    m.ui(()->{
     verifying=false;refresh();
     if(file!=ready||!requireReady()||!m.foreground)return;
     if(!m.getPackageManager().canRequestPackageInstalls()){installPrompt();return;}
     try{launchInstaller(file);}catch(RuntimeException e){m.toast("系统未能打开安装页面，请检查应用安装权限");}
    });
   }catch(Exception e){
    m.ui(()->{verifying=false;if(file==ready)forget();refresh();if(m.foreground)m.toast("安装包校验失败，请重新下载");});
   }
  });
 }
 void launchInstaller(File file){
  Uri uri=Uri.parse("content://"+ShareFile.AUTH+"/"+file.getName());
  Intent intent=new Intent(Intent.ACTION_VIEW).setDataAndType(uri,MIME).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
  intent.setClipData(ClipData.newRawUri("时光相册",uri));
  m.startActivity(intent);
 }
}
