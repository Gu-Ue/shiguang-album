package org.shiguang.album;
import java.net.*;
import java.util.*;
import java.util.concurrent.*;
import java.io.*;

// Connect two encrypted streams. No HTTP parser or authentication secrets in the relay.
final class Tunnel {
 volatile ServerSocket incoming,loop;
 final BlockingQueue<Socket> pool=new ArrayBlockingQueue<>(3);
 final Set<Socket> active=Collections.synchronizedSet(new HashSet<Socket>());
 volatile String host="";
 // A routing hint only. Certificate and pairing checks still apply to every request.
 static boolean overlay(String remote){
  if(remote==null||!remote.startsWith("100."))return false;
  int end=remote.indexOf('.',4);
  if(end<6||end>7)return false;
  try{
   int second=Integer.parseInt(remote.substring(4,end));
   return second>=64&&second<=127&&android.util.Patterns.IP_ADDRESS.matcher(remote).matches();
  }catch(NumberFormatException invalid){return false;}
 }
 static String wifi(){
  try{NetworkInterface n=NetworkInterface.getByName("wlan0");if(n!=null)for(InetAddress a:Collections.list(n.getInetAddresses()))if(a instanceof Inet4Address)return a.getHostAddress();}catch(Exception ignored){}
  return "";
 }
 synchronized void start(String remote)throws Exception{
  if(overlay(remote)){stop();return;}
  if(remote.equals(host)&&loop!=null&&!loop.isClosed()&&incoming!=null&&incoming.getInetAddress().getHostAddress().equals(wifi()))return;
  stop();
  String ip=wifi();
  if(ip.isEmpty()||!android.util.Patterns.IP_ADDRESS.matcher(remote).matches()||remote.startsWith("127."))return;
  ServerSocket server=new ServerSocket();
  server.setReuseAddress(true);
  server.bind(new InetSocketAddress(ip,18765),4);
  ServerSocket local=new ServerSocket(0,4,InetAddress.getByName("127.0.0.1"));
  incoming=server;loop=local;host=remote;
  new Thread(()->{
   while(!server.isClosed())try{
    Socket peer=server.accept();
    if(!peer.getInetAddress().getHostAddress().equals(remote)||!pool.offer(peer))peer.close();
   }catch(IOException e){break;}
  },"album-in").start();
  new Thread(()->{
   while(!local.isClosed())try{
    Socket client=local.accept();
    Socket peer=nextPeer();
    if(peer==null||local.isClosed()){client.close();if(peer!=null)peer.close();continue;}
    active.add(client);active.add(peer);
    new Thread(()->pipe(peer,client)).start();new Thread(()->pipe(client,peer)).start();
   }catch(Exception e){break;}
  },"album-local").start();
 }
 Socket nextPeer()throws InterruptedException{
  for(int i=0;i<5;i++){
   Socket s=pool.poll(4,TimeUnit.SECONDS);
   if(s==null)return null;
   // The desktop waits for a TLS ClientHello. A queued socket at EOF is from an old session.
   try{s.setSoTimeout(15);s.getInputStream().read();}
   catch(SocketTimeoutException ready){try{s.setSoTimeout(35000);return s;}catch(IOException ignored){}}
   catch(IOException ignored){}
   close(s);
  }
  return null;
 }
 void pipe(Socket a,Socket b){
  try{byte[] buf=new byte[65536];int n;InputStream in=a.getInputStream();OutputStream out=b.getOutputStream();
   while((n=in.read(buf))!=-1){out.write(buf,0,n);out.flush();}
  }catch(Exception ignored){}finally{close(a);close(b);active.remove(a);active.remove(b);}
 }
 static void close(Closeable s){try{if(s!=null)s.close();}catch(Exception ignored){}}
 synchronized void stop(){
  close(incoming);close(loop);host="";
  Socket s;while((s=pool.poll())!=null)close(s);
  synchronized(active){for(Socket a:active)close(a);active.clear();}
 }
}
