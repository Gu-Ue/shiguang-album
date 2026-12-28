package org.shiguang.album;
import android.content.*;
import android.net.Uri;
import android.os.*;
import android.graphics.*;
import android.media.*;
import org.json.*;
import java.io.*;
import java.net.*;
import java.nio.ByteBuffer;
import java.nio.channels.FileChannel;
import java.security.*;
import java.security.cert.X509Certificate;
import javax.net.ssl.*;
import java.util.*;
import java.util.zip.*;

final class Vault {
 static class Item {
  String id,tag,name,album,date,previewKey,dateSource,category,searchNotes; boolean noMemory;
  String key(){return previewKey;}
  String displayKey;
  boolean enhanced(){return !previewKey.equals(displayKey);}
  boolean phoneMovie(){
   return video&&previewKey.indexOf('-')>=0&&name.toLowerCase(Locale.ROOT).matches(".*\\.(3gp|3gpp|3g2|3gp2|3gpp2)");
  }
  JSONArray virtualAlbums;
  long size,offset; boolean video; int bytes,seconds,width,height;
  Item(JSONObject j)throws Exception {
   id=j.getString("id");tag=j.getString("tag");previewKey=VersionKey.preview(tag,j.has("version")?j.optString("version",""):null);name=j.getString("name");album=j.getString("album");date=j.getString("date");video=j.getBoolean("video");size=j.getLong("size");
   displayKey=VersionKey.display(previewKey,video?"":j.optString("enhanced",""));
   dateSource=j.optString("dateSource","");category=j.optString("category","");noMemory=j.optBoolean("noMemory");
   JSONObject note=j.optJSONObject("notes");
   virtualAlbums=note==null?null:note.optJSONArray("albums");
   searchNotes=category+(note==null?"":" "+note.optString("tags")+" "+note.optString("albums")+" "+note.optString("note"));
   if(date.length()<10||date.charAt(4)!='-'||date.charAt(7)!='-')throw new IOException("预览日期格式不正确");
   if(!VersionKey.hex(id,24)||size<=0)throw new IOException("预览目录格式错误");
   width=j.optInt("width",0);height=j.optInt("height",0);
   offset=j.optLong("offset",-1);bytes=j.optInt("bytes",0);seconds=j.optInt("seconds",0);
  }
 }
 static List<Item> parse(String json)throws Exception {
  JSONArray a=new JSONArray(json);
  List<Item> list=new ArrayList<>(a.length());
  for(int i=0;i<a.length();i++)list.add(new Item(a.getJSONObject(i)));
  return list;
 }
 final Tunnel tunnel=new Tunnel();
 final Wake wake=new Wake(this);
 final Context ctx;
 final SharedPreferences pref;
 final File folder,catalog;
 volatile List<Item> list=Collections.emptyList();
 volatile Map<String,Item> packed=Collections.emptyMap();
 volatile FileInputStream stream;
 volatile long base;
 final SSLSocketFactory tls;
 Vault(Context c)throws Exception {
  ctx=c.getApplicationContext();pref=ctx.getSharedPreferences("album",0);
  folder=new File(ctx.getFilesDir(),"small");folder.mkdirs();catalog=new File(ctx.getFilesDir(),"online.json");
  SSLContext ssl=SSLContext.getInstance("TLS");
  ssl.init(null,new TrustManager[]{new X509TrustManager(){
   public void checkClientTrusted(X509Certificate[] a,String s)throws java.security.cert.CertificateException{throw new java.security.cert.CertificateException();}
   public X509Certificate[] getAcceptedIssuers(){return new X509Certificate[0];}
   public void checkServerTrusted(X509Certificate[] a,String s)throws java.security.cert.CertificateException{
    try{a[0].checkValidity();if(valid(a[0]))return;}catch(Exception ignored){}
    throw new java.security.cert.CertificateException("不是配套电脑证书");
   }
  }},new SecureRandom());tls=ssl.getSocketFactory();
 }
 static boolean valid(java.security.cert.Certificate cert)throws Exception{
  byte[] h=MessageDigest.getInstance("SHA-256").digest(cert.getEncoded());
  StringBuilder s=new StringBuilder();for(byte b:h)s.append(String.format(Locale.US,"%02x",b&255));
  return Pin.VALUE.equals(s.toString());
 }
 void load()throws Exception{
  String saved=pref.getString("pack","");
  Exception failure=null;
  if(!saved.isEmpty())try{open(Uri.parse(saved));}catch(Exception e){failure=e;}
  if(catalog.exists())list=parse(new String(read(new FileInputStream(catalog),32000000),"UTF-8"));
  if(failure!=null)throw new IOException("请重新选择 Download 中的离线包");
 }
 synchronized void open(Uri uri)throws Exception{
  ParcelFileDescriptor p=ctx.getContentResolver().openFileDescriptor(uri,"r");
  FileInputStream input=new ParcelFileDescriptor.AutoCloseInputStream(p);
  try{
   DataInputStream d=new DataInputStream(input);byte[] magic=new byte[8];d.readFully(magic);
   if(!new String(magic,"US-ASCII").equals("SGALBUM1"))throw new IOException("请选择 .sgalbum 离线包");
   int len=d.readInt();if(len<2||len>32000000)throw new IOException("离线包无效");
   byte[] b=new byte[len];d.readFully(b);
   List<Item> items=parse(new String(b,"UTF-8"));
   Map<String,Item> map=new HashMap<>();
   long max=input.getChannel().size()-12-len;
   for(Item x:items){
    if(x.bytes<=0||x.bytes>2000000||x.offset<0||x.offset>max-x.bytes)throw new IOException("离线包不完整");
    map.put(x.key(),x);
   }
   if(stream!=null)stream.close();
   stream=input;packed=map;base=12L+len;
   if(!catalog.exists())list=items;
   pref.edit().putString("pack",uri.toString()).commit();
  }catch(Exception e){input.close();throw e;}
 }
 File small(Item x){return new File(folder,x.displayKey+".jpg");}
 // The private JPEG files are replaced atomically. Only the shared offline
 // pack descriptor needs the same lock as open().
 static class PreviewBuffer {
  byte[] data;
  int length;
  boolean packed;
  byte[] bytes(int n)throws IOException{
   if(n<1||n>2000000)throw new IOException("预览大小无效");
   length=n;
   if(n>131072)return new byte[n];
   if(data==null||n>data.length)data=new byte[n];
   return data;
  }
 }
 static class Scratch extends PreviewBuffer {
  Scratch(){data=new byte[32768];}
  final byte[] pixels=new byte[TileStore.SLOT];
  final ByteBuffer buffer=ByteBuffer.wrap(pixels);
  private int[] colors;
  private boolean direct=true;
  // Some decoders supply ARGB even for opaque JPEGs. Fall back to converting
  // the tiny rectangle explicitly if the direct RGB_565 copy is unavailable.
  int transfer(Bitmap b,boolean write){
   int w=b.getWidth(),h=b.getHeight(),stride=(w*2+3)&~3;
   if(w>40||h>40)return 0;
   if(direct&&b.getConfig()==Bitmap.Config.RGB_565&&b.getRowBytes()==stride)try{
    buffer.clear();
    if(write)b.copyPixelsToBuffer(buffer);else b.copyPixelsFromBuffer(buffer);
    return stride*h;
   }catch(RuntimeException unsupported){direct=false;}
   if(colors==null)colors=new int[1600];
   if(write)b.getPixels(colors,0,w,0,0,w,h);
   for(int y=0;y<h;y++)for(int x=0;x<w;x++){
    int off=stride*y+x*2,at=y*w+x;
    if(write){
     int c=colors[at];
     int v=((c>>>8)&0xf800)|((c>>>5)&0x07e0)|((c>>>3)&31);
     pixels[off]=(byte)v;pixels[off+1]=(byte)(v>>>8);
    }else{
     int v=(pixels[off]&255)|((pixels[off+1]&255)<<8);
     int r=(v>>>11)*255/31,g=((v>>>5)&63)*255/63,bv=(v&31)*255/31;
     colors[at]=0xff000000|(r<<16)|(g<<8)|bv;
    }
   }
   if(!write)b.setPixels(colors,0,w,0,0,w,h);
   return stride*h;
  }

 }
 private static final ThreadLocal<Scratch> scratch=ThreadLocal.withInitial(Scratch::new);
 private static TileStore store;
 private TileStore tileStore(){
  synchronized(Vault.class){
   if(store==null)store=new TileStore(new File(ctx.getCacheDir(),"grid-40-v1.bin"));
   return store;
  }
 }
 void closeTiles(){synchronized(Vault.class){if(store!=null)store.close();}}
 private byte[] previewBytes(Item x,PreviewBuffer work)throws Exception{
  File f=small(x);
  if(work!=null)work.packed=false;
  if(packed.isEmpty()||f.isFile()){
   try(FileInputStream in=new FileInputStream(f)){
    long n=in.getChannel().size();
    if(n<1||n>2000000)throw new IOException("预览大小无效");
    byte[] b=work==null?new byte[(int)n]:work.bytes((int)n);
    new DataInputStream(in).readFully(b,0,(int)n);
    return b;
   }catch(FileNotFoundException missing){
    if(packed.isEmpty())throw missing;
   }
  }
  synchronized(this){
   Item entry=packed.get(x.displayKey);
   if(entry==null||stream==null)throw new FileNotFoundException();
   if(work!=null)work.packed=true;
   byte[] data=work==null?new byte[entry.bytes]:work.bytes(entry.bytes);
   ByteBuffer b=ByteBuffer.wrap(data,0,entry.bytes);
   FileChannel ch=stream.getChannel();
   while(b.hasRemaining())if(ch.read(b,base+entry.offset+b.position())<=0)throw new EOFException();
   return data;
  }
 }
 byte[] blob(Item x)throws Exception{return previewBytes(x,null);}
 // Standard previews are at most 320px. Bound unknown/legacy inputs before
 // allocating a bitmap. Never decode originals while populating a grid.
 Bitmap preview(Item item,int sample){
  try{
   Scratch s=scratch.get();
   byte[] bytes=previewBytes(item,s);
   BitmapFactory.Options opts=new BitmapFactory.Options();
   if(s.packed||item.key().length()!=65||s.length>131072){
    // Android can report already sampled bounds. Read the source size first,
    // then choose a single sample for the actual pixel decode.
    opts.inSampleSize=1;
    opts.inJustDecodeBounds=true;
    BitmapFactory.decodeByteArray(bytes,0,s.length,opts);
    int edge=Math.max(opts.outHeight,opts.outWidth);
    if(edge<=0||edge>32768)return null;
    opts.inJustDecodeBounds=false;
    while(edge>(384/sample)*opts.inSampleSize)opts.inSampleSize*=2;
   }else opts.inSampleSize=sample;
   if(sample>1)opts.inPreferredConfig=Bitmap.Config.RGB_565;
   return BitmapFactory.decodeByteArray(bytes,0,s.length,opts);
  }catch(Exception ignored){return null;}
 }
 Bitmap tiny(Item item,boolean micro){
  if(!micro||item.enhanced()||item.key().length()!=65)return preview(item,micro?8:4);
  Scratch s=scratch.get();TileStore disk=tileStore();
  int wh=disk.read(item.key(),s.pixels);
  if(wh!=0)try{
   Bitmap b=Bitmap.createBitmap(wh>>8,wh&255,Bitmap.Config.RGB_565);
   if(s.transfer(b,false)>0)return b;
  }catch(RuntimeException ignored){}
  Bitmap b=preview(item,8);
  if(b!=null)try{
   int n=s.transfer(b,true);
   if(n>0)disk.put(item.key(),s.pixels,b.getWidth(),b.getHeight(),n);
  }catch(RuntimeException ignored){}
  return b;
 }
 Bitmap thumb(Item x){return preview(x,1);}
 static byte[] read(InputStream source,int max)throws IOException{
  try(InputStream in=source;ByteArrayOutputStream bytes=new ByteArrayOutputStream()){
   byte[] buf=new byte[32768];int n;
   while((n=in.read(buf))!=-1){if(bytes.size()+n>max)throw new IOException("数据过大");bytes.write(buf,0,n);}
   return bytes.toByteArray();
  }
 }
 String address(){return pref.getString("host","");}
 String token(){return pref.getString("token","");}
 String savedAddress(boolean remote){
  String current=address();
  return !current.isEmpty()&&Tunnel.overlay(current)==remote?current:pref.getString(remote?"host.remote":"host.local","");
 }
 // Successful endpoints only. Seed older installations from the two saved routes.
 List<String> recentAddresses(){
  LinkedHashSet<String> seen=new LinkedHashSet<>();
  seen.add(address());
  for(String value:pref.getString("host.recent","").split(","))seen.add(value);
  seen.add(savedAddress(true));seen.add(savedAddress(false));
  ArrayList<String> out=new ArrayList<>();
  for(String value:seen){
   if(!value.contains(":")&&!value.startsWith("127.")&&android.util.Patterns.IP_ADDRESS.matcher(value).matches())out.add(value);
   if(out.size()==6)break;
  }
  return out;
 }
 void rememberConnection(String host,String key){
  List<String> recent=recentAddresses();
  recent.remove(host);recent.add(0,host);
  if(recent.size()>6)recent.remove(6);
  SharedPreferences.Editor change=pref.edit();
  if(!address().isEmpty()&&!pref.contains(Tunnel.overlay(address())?"host.remote":"host.local"))change.putString(Tunnel.overlay(address())?"host.remote":"host.local",address());
  change.putString(Tunnel.overlay(host)?"host.remote":"host.local",host);
  change.putString("host.recent",String.join(",",recent));
  change.putString("host",host).putString("token",key).commit();
 }
 long lastSignal;
 String lastIp="";
 static String hex(byte[] b){
  StringBuilder s=new StringBuilder();
  for(byte v:b){s.append(Character.forDigit((v>>4)&15,16));s.append(Character.forDigit(v&15,16));}
  return s.toString();
 }
 synchronized void announce(String host,String key){
  if(Tunnel.overlay(host))return;
  try{
   String ip=Tunnel.wifi();
   if(ip.isEmpty()||host.isEmpty()||key.isEmpty()||host.startsWith("127.")||(!host.equals(address())&&!host.equals(savedAddress(false)))||!key.equals(token()))return;
   long now=SystemClock.elapsedRealtime();
   if(ip.equals(lastIp)&&now-lastSignal<4500)return;
   lastIp=ip;lastSignal=now;
   String message="SG1|"+ip+"|"+(System.currentTimeMillis()/1000)+"|"+UUID.randomUUID().toString().replace("-","");
   javax.crypto.Mac mac=javax.crypto.Mac.getInstance("HmacSHA256");
   mac.init(new javax.crypto.spec.SecretKeySpec(MessageDigest.getInstance("SHA-256").digest(key.getBytes("US-ASCII")),"HmacSHA256"));
   byte[] data=(message+"|"+hex(mac.doFinal(message.getBytes("US-ASCII")))).getBytes("US-ASCII");
   try(DatagramSocket socket=new DatagramSocket(0,InetAddress.getByName(ip))){
    DatagramPacket packet=new DatagramPacket(data,data.length,InetAddress.getByName(host),18766);
    socket.send(packet);socket.send(packet);
   }
  }catch(Exception ignored){}
 }
 byte[] people()throws Exception {
  byte[] result=get("people",5000000);new JSONArray(new String(result,"UTF-8"));
  save(new File(ctx.getFilesDir(),"people.json"),result);return result;
 }
 byte[] savedPeople()throws Exception{return read(new FileInputStream(new File(ctx.getFilesDir(),"people.json")),5000000);}
 void saveScene(File file,byte[] data)throws IOException{
  save(file,data);
  File[] entries=ctx.getCacheDir().listFiles(f->f.getName().startsWith("scene-"));
  if(entries!=null&&entries.length>40){
   Arrays.sort(entries,Comparator.comparingLong(File::lastModified));
   for(int i=0;i<entries.length-40;i++)entries[i].delete();
  }
 }
 List<String> similar(Item item)throws Exception{
  if(item.video||item.key().length()!=65)throw new IOException("请先同步新版照片预览");
  File file=new File(ctx.getCacheDir(),"scene-similar-"+item.key());
  boolean offline=false;
  byte[] data;
  try{data=get("similar/"+item.key(),100000);}
  catch(Exception e){
   if(!file.isFile())throw new IOException("连接电脑后才能首次查找相似照片");
   data=read(new FileInputStream(file),100000);offline=true;
  }
  JSONObject response=new JSONObject(new String(data,"UTF-8"));
  if(response.has("error"))throw new IOException(response.optString("error"));
  if(!item.id.equals(response.optString("source"))||!item.key().equals(item.tag+"-"+response.optString("version")))
   throw new IOException("照片版本不一致，请重新同步相册");
  JSONArray rows=response.getJSONArray("matches");
  Map<String,String> expected=new LinkedHashMap<>();
  for(int i=0;i<Math.min(60,rows.length());i++){
   JSONObject row=rows.getJSONObject(i);
   if(!item.id.equals(row.getString("id")))expected.put(row.getString("id"),row.getString("version"));
  }
  Set<String> available=new HashSet<>();
  for(Item x:list){
   String version=expected.get(x.id);
   if(version!=null&&!x.video&&x.key().equals(x.tag+"-"+version))available.add(x.id);
  }
  List<String> result=new ArrayList<>();
  result.add(offline?"相似照片（上次结果）":"相似照片");
  for(String id:expected.keySet())if(available.contains(id))result.add(id);
  if(!offline)try{saveScene(file,data);}catch(IOException ignored){}
  return result;
 }
 List<String> find(String query)throws Exception{
  String key=hex(MessageDigest.getInstance("SHA-256").digest(query.getBytes("UTF-8")));
  File file=new File(ctx.getCacheDir(),"scene-"+key);
  byte[] data;
  try{
   data=get("find?q="+URLEncoder.encode(query,"UTF-8"),100000);
   new JSONArray(new String(data,"UTF-8"));saveScene(file,data);
  }catch(Exception e){if(!file.isFile())throw e;data=read(new FileInputStream(file),100000);key="offline";}
  JSONArray a=new JSONArray(new String(data,"UTF-8"));
  List<String> result=new ArrayList<>();
  result.add(key.equals("offline")?"上次结果":"画面相似度");
  for(int i=0;i<a.length();i++)result.add(a.getString(i));
  return result;
 }


 List<String> textMatches(String word)throws Exception{
  byte[] data=get("text?q="+URLEncoder.encode(word,"UTF-8"),2000000);
  JSONArray items=new JSONArray(new String(data,"UTF-8"));
  List<String> ids=new ArrayList<>();
  ids.add("图片文字");
  for(int i=0;i<items.length();i++)ids.add(items.getString(i));
  return ids;
 }
 volatile String directHost="";
 HttpsURLConnection request(String host,String path,String key,String code,long start,long end)throws Exception{
  if(!android.util.Patterns.IP_ADDRESS.matcher(host).matches()||host.contains(":"))throw new IOException("请填写电脑的 IPv4 地址");
  // A paired, certificate-pinned loopback bridge can be supplied over USB.
  if(!key.isEmpty()&&code==null&&!path.equals("ping")&&!path.equals("wake/open")&&!path.equals("upload-status")){
   try(Socket test=new Socket()){
    test.connect(new InetSocketAddress("127.0.0.1",18768),120);
    return send("127.0.0.1:18768",path,key,null,start,end);
   }catch(IOException ignored){}
  }
  if(code==null&&Wake.needed(path)&&!key.isEmpty()){
   if(!path.equals("upload-status")&&!Tunnel.overlay(host)&&Tunnel.wifi().isEmpty()&&!savedAddress(true).isEmpty())host=savedAddress(true);
   wake.ensure(host,key);
  }
  if(Tunnel.overlay(host)){
   if(!tunnel.host.isEmpty())tunnel.stop();
   return send(host+":18765",path,key,code,start,end);
  }
  try{tunnel.start(host);}catch(Exception ignored){}
  if(start<=0)announce(host,key);
  boolean reverse=host.equals(tunnel.host)&&(!tunnel.pool.isEmpty()||!tunnel.active.isEmpty());
  if(!reverse&&host.equals(tunnel.host)&&!host.equals(directHost)){
   int waits=path.equals("ping")&&!savedAddress(true).isEmpty()?3:22;
   for(int n=0;n<waits&&tunnel.pool.isEmpty();n++)Thread.sleep(100);
   reverse=!tunnel.pool.isEmpty();
  }
  String route=reverse?"127.0.0.1:"+tunnel.loop.getLocalPort():host+":18765";
  try{
   HttpsURLConnection c=send(route,path,key,code,start,end);
   if(!reverse)directHost=host;
   return c;
  }
  catch(IOException e){
   directHost="";
   if(e.getMessage()!=null&&(e.getMessage().startsWith("配对")||e.getMessage().startsWith("请用")||e.getMessage().startsWith("目录")))throw e;
   if(host.equals(tunnel.host)&&!tunnel.pool.isEmpty())return send("127.0.0.1:"+tunnel.loop.getLocalPort(),path,key,code,start,end);
   throw e;
  }
 }
 HttpsURLConnection send(String host,String path,String key,String code,long start,long end)throws Exception{
  HttpsURLConnection c=(HttpsURLConnection)new URL("https://"+host+"/"+path).openConnection(Proxy.NO_PROXY);
  c.setSSLSocketFactory(tls);
  c.setHostnameVerifier((h,s)->{try{return valid(s.getPeerCertificates()[0]);}catch(Exception e){return false;}});
  c.setInstanceFollowRedirects(false);c.setUseCaches(false);
  boolean quick=path.equals("ping")&&!savedAddress(true).isEmpty()&&!host.startsWith("127.")&&!Tunnel.overlay(host.split(":")[0]);
  c.setConnectTimeout(path.equals("wake/open")?1100:quick?1200:4500);c.setReadTimeout(quick?1800:25000);
  c.setRequestProperty("Accept-Encoding","identity");
  if(!key.isEmpty())c.setRequestProperty("Authorization","Bearer "+key);
  if(start>=0)c.setRequestProperty("Range","bytes="+start+"-"+end);
  if(code!=null){
   c.setRequestMethod("POST");c.setDoOutput(true);c.setFixedLengthStreamingMode(8);
   try(OutputStream out=c.getOutputStream()){out.write(code.getBytes("US-ASCII"));}
  }
  int n=c.getResponseCode();
  if(n!=((start>=0)?206:200)){
   c.disconnect();
   if(path.startsWith("app-update/")){
    if(n==404)throw new IOException("电脑端尚未提供应用更新，请重启新版电脑相册");
    if(n==409)throw new IOException("安装包已更新，请重新检查");
    if(n==503)throw new IOException("电脑上的安装包不可用，请重新生成");
   }
   if(path.startsWith("compat/")){
    if(n==413||n==504)throw new IOException("视频较大或转换超时，请在电脑上播放");
    if(n==429)throw new IOException("电脑正在转换其他视频，请稍后再试");
    if(n==422||n==415)throw new IOException("无法转换这个视频，请在电脑上检查原件");
    if(n==404)throw new IOException("请更新电脑端后使用兼容播放");
   }
   throw new IOException(n==426?"请升级手机端后重新核对":n==503?"电脑正在准备画面索引，请稍后再试":n==401?"请用电脑上的新配对码连接":n==403?"配对码错误或过期，请在电脑上换新码":n==404||n==409?"目录有变化，请刷新同步":"连接失败 "+n);
  }
  return c;
 }
 final ThreadLocal<Boolean> usb=new ThreadLocal<>();
 byte[] get(String path,int max)throws Exception{
  HttpsURLConnection c=Boolean.TRUE.equals(usb.get())?send("127.0.0.1:18769",path,token(),null,-1,-1):request(address(),path,token(),null,-1,-1);
  try(InputStream in=c.getInputStream()){
   long n=c.getContentLengthLong();
   if(n>max)throw new IOException("数据过大");
   if(n<0||c.getContentEncoding()!=null)return read(in,max);
   byte[] bytes=new byte[(int)n];
   new DataInputStream(in).readFully(bytes);
   return bytes;
  }
 }
 interface RouteCheck {void check(String host)throws Exception;}
 static String chooseRoute(String local,String remote,RouteCheck probe)throws Exception{
  if(!local.isEmpty()){
   try{probe.check(local);return local;}
   catch(IOException failed){if(remote.isEmpty())throw failed;}
  }
  if(remote.isEmpty())throw new IOException("请先填写电脑地址");
  probe.check(remote);
  return remote;
 }
 // Learn the other interface only from an authenticated, certificate-pinned ping.
 void acceptPing(String host,String key,byte[] response)throws Exception{
  JSONObject routes=new JSONObject(new String(response,"UTF-8")).optJSONObject("routes");
  if(routes!=null){
   String local=routes.optString("local",""),remote=routes.optString("tailscale","");
   if((host.equals(local)||host.equals(remote))&&Tunnel.overlay(remote)
      &&android.util.Patterns.IP_ADDRESS.matcher(local).matches()&&!local.contains(":")
      &&InetAddress.getByName(local).isSiteLocalAddress()){
    pref.edit().putString("host.local",local).putString("host.remote",remote).apply();
   }
  }
  if(!host.equals(address())||!key.equals(token()))rememberConnection(host,key);
 }
 String autoConnect()throws Exception{return autoConnect(false);}
 String autoConnect(boolean explicit)throws Exception{
  String key=token();
  if(key.isEmpty())throw new IOException("请先配对");
  try(Socket test=new Socket()){
   test.connect(new InetSocketAddress("127.0.0.1",18768),120);
   read(send("127.0.0.1:18768","ping",key,null,-1,-1).getInputStream(),4000);
   return "USB";
  }catch(IOException ignored){}
  String local=savedAddress(false),remote=savedAddress(true);
  if(explicit&&!remote.isEmpty()&&Tunnel.wifi().isEmpty())local="";
  String result=chooseRoute(local,remote,host->{
   if(explicit)wake.ensure(host,key);
   byte[] body=read(request(host,"ping",key,null,-1,-1).getInputStream(),4000);
   acceptPing(host,key,body);
  });
  return Tunnel.overlay(result)?"Tailscale":"局域网";
 }
 void connect(String host,String code)throws Exception{
  String key=token();
  if(code.length()>0){
   if(!code.matches("[0-9]{8}"))throw new IOException("请输入 8 位配对码");
   byte[] b=read(request(host,"pair","",code,-1,-1).getInputStream(),4000);
   key=new JSONObject(new String(b,"UTF-8")).getString("token");
  }
  if(key.isEmpty())throw new IOException("首次连接需输入电脑上的 8 位配对码");
  // An explicit network check must reach the entered address, even with USB attached.
  if(code.isEmpty()&&!host.equals("127.0.0.1"))wake.ensure(host,key);
  byte[] response=read(request(host,"ping",key,null,-1,-1).getInputStream(),4000);
  acceptPing(host,key,response);
 }
 interface Progress{void report(int done,int total);}
 static void save(File f,byte[] b)throws IOException{
  File tmp=new File(f.getPath()+".part");
  try(FileOutputStream out=new FileOutputStream(tmp)){out.write(b);}
  if(!tmp.renameTo(f))throw new IOException("空间不足，未保存");
 }
 static boolean validPreview(byte[] data,int n){
  if(n<4||n>data.length||data[n-2]!=(byte)255||data[n-1]!=(byte)217)return false;
  BitmapFactory.Options opt=new BitmapFactory.Options();opt.inJustDecodeBounds=true;
  BitmapFactory.decodeByteArray(data,0,n,opt);
  return opt.outWidth>0&&opt.outHeight>0;
 }
 int sync(Progress progress)throws Exception{
  byte[] meta=get("catalog",32000000);
  List<Item> next=parse(new String(meta,"UTF-8"));
  if(next.isEmpty()&&!list.isEmpty())throw new IOException("电脑目录为空，请重新扫描");
  List<String> need=new ArrayList<>();
  // Only the current file length is valid when reusing the sync buffer.
  PreviewBuffer check=new PreviewBuffer();
  for(Item x:next){
   if(Thread.currentThread().isInterrupted())throw new InterruptedIOException();
   try{
    byte[] bytes=previewBytes(x,check);
    if(validPreview(bytes,check.length))continue;
   }catch(Exception ignored){}
   need.add(x.displayKey);
  }
  for(int i=0;i<need.size();i+=32){
   if(Thread.currentThread().isInterrupted())throw new InterruptedIOException();
   List<String> slice=need.subList(i,Math.min(i+32,need.size()));
   progress.report(i,need.size());
   try(ZipInputStream z=new ZipInputStream(new ByteArrayInputStream(get("batch/"+String.join(",",slice),12000000)))){
    ZipEntry entry;Set<String> seen=new HashSet<>();
    while((entry=z.getNextEntry())!=null){
     if(!seen.add(entry.getName())||!slice.contains(entry.getName())||entry.getSize()<1||entry.getSize()>2000000)throw new IOException("预览格式不正确");
     byte[] data=new byte[(int)entry.getSize()];new DataInputStream(z).readFully(data);
     if(!validPreview(data,data.length))throw new IOException("预览损坏，请重新同步");
     save(new File(folder,entry.getName()+".jpg"),data);
     if(seen.size()%8==0&&seen.size()<slice.size())progress.report(i+seen.size(),need.size());
    }
    if(seen.size()!=slice.size())throw new IOException("部分预览未生成，请重试同步");
    progress.report(i+slice.size(),need.size());
   }
  }
  save(catalog,meta);list=next;
  return need.size();
 }
 Bitmap original(Item x,java.util.function.BooleanSupplier current)throws Exception{
  return picture(x,false,current);
 }
 Bitmap picture(Item x,boolean enhanced,java.util.function.BooleanSupplier current)throws Exception{
  if(!current.getAsBoolean())throw new InterruptedIOException();
  byte[] data=get("media/"+(enhanced?x.displayKey:x.key()),100000000);
  if(!current.getAsBoolean())throw new InterruptedIOException();
  BitmapFactory.Options opts=new BitmapFactory.Options();
  opts.inJustDecodeBounds=true;BitmapFactory.decodeByteArray(data,0,data.length,opts);
  if(opts.outWidth<1)throw new IOException("手机无法解码此格式");
  opts.inJustDecodeBounds=false;opts.inSampleSize=1;
  while((long)opts.outWidth*opts.outHeight/opts.inSampleSize/opts.inSampleSize>18000000)opts.inSampleSize*=2;
  Bitmap im=BitmapFactory.decodeByteArray(data,0,data.length,opts);
  if(im==null)throw new IOException("无法解码照片");
  int o=1;
  try{o=new ExifInterface(new ByteArrayInputStream(data)).getAttributeInt(ExifInterface.TAG_ORIENTATION,1);}catch(Exception ignored){}
  Matrix m=new Matrix();if(o==6||o==5)m.postRotate(90);if(o==3||o==4)m.postRotate(180);if(o==8||o==7)m.postRotate(-90);
  if(o==2||o==4||o==5||o==7)m.postScale(-1,1);
  return m.isIdentity()?im:Bitmap.createBitmap(im,0,0,im.getWidth(),im.getHeight(),m,true);
 }
 class Video extends MediaDataSource{
  final Item x; volatile boolean stopped;long start=-1;byte[] block;byte[] first;
  final long size;
  Video(Item item){this(item,null);}
  Video(Item item,byte[] clip){x=item;first=clip;size=clip==null?x.size:clip.length;}
  public long getSize(){return size;}
  public synchronized int readAt(long p,byte[] buffer,int off,int len)throws IOException{
   if(stopped||p<0||p>=size)return -1;if(len==0)return 0;
   try{
    if(first!=null&&p<first.length){
     int size=Math.min(len,first.length-(int)p);System.arraycopy(first,(int)p,buffer,off,size);return size;
    }
    if(block==null||p<start||p>=start+block.length){
     long end=Math.min(size-1,p+1048575);
     byte[] data=read(request(address(),"media/"+x.key(),token(),null,p,end).getInputStream(),1048576);
     if(data.length!=end-p+1)throw new EOFException();
     start=p;block=data;if(p==0)first=data;
    }
    int n=Math.min(len,block.length-(int)(p-start));System.arraycopy(block,(int)(p-start),buffer,off,n);return n;
   }catch(Exception ex){throw new IOException(ex);}
  }
  public void close(){stopped=true;}
 }
}
