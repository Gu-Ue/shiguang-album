package org.shiguang.album;

import android.os.SystemClock;
import java.io.*;
import java.net.*;
import java.security.MessageDigest;
import java.util.UUID;
import javax.crypto.Mac;
import javax.crypto.spec.SecretKeySpec;

/** Only deliberate actions use this path. Background probes and grid reads never wake a PC. */
final class Wake {
 final Vault vault;
 private long last;
 private String endpoint="";
 volatile boolean disconnected;
 Wake(Vault vault){this.vault=vault;}

 static boolean needed(String path){
  return path.equals("app-update/check")||path.startsWith("media/")||path.startsWith("share-image/")||
    path.startsWith("similar/")||path.startsWith("find?")||path.startsWith("text?")||
    path.equals("verify/start-v2")||path.equals("catalog")||path.equals("upload-status")||path.equals("marks");
 }
 static String label(String key){
  try{
   MessageDigest sha=MessageDigest.getInstance("SHA-256");
   String token=Vault.hex(sha.digest(key.getBytes("US-ASCII")));
   return Vault.hex(sha.digest(("device:"+token).getBytes("US-ASCII"))).substring(0,12);
  }catch(Exception e){return "";}
 }
 static byte[] packet(String from,String to,String key,long stamp,String nonce)throws Exception{
  String msg="SGW1|"+from+"|"+to+"|"+stamp+"|"+nonce;
  Mac mac=Mac.getInstance("HmacSHA256");
  mac.init(new SecretKeySpec(MessageDigest.getInstance("SHA-256").digest(key.getBytes("US-ASCII")),"HmacSHA256"));
  return (msg+"|"+Vault.hex(mac.doFinal(msg.getBytes("US-ASCII")))).getBytes("US-ASCII");
 }
 boolean signal(String host,String key){
  try{
   if(key.isEmpty()||!key.equals(vault.token()))return false;
   if(!Tunnel.overlay(host)&&!Wireless.local(host))return false;
   InetAddress to=InetAddress.getByName(host);
   try(DatagramSocket s=Tunnel.overlay(host)?new DatagramSocket():
        new DatagramSocket(0,InetAddress.getByName(Tunnel.wifi()))){
    s.connect(to,18770);
    String from=s.getLocalAddress().getHostAddress();
    if(Tunnel.overlay(host)?!Tunnel.overlay(from):!Wireless.local(from))return false;
    byte[] b=packet(from,host,key,System.currentTimeMillis()/1000,UUID.randomUUID().toString().replace("-",""));
    DatagramPacket datagram=new DatagramPacket(b,b.length,to,18770);
    s.send(datagram);s.send(datagram);
   }
   return true;
  }catch(Exception unavailable){return false;}
 }
 synchronized void reset(){
  disconnected=true;endpoint="";last=0;
 }
 synchronized void ensure(String host,String key)throws Exception{
  if(host.isEmpty()||key.isEmpty())return;
  disconnected=false;
  if(endpoint.equals(host)&&SystemClock.elapsedRealtime()-last<15000)return;
  if(!Tunnel.overlay(host))try{vault.tunnel.start(host);}catch(Exception ignored){}
  boolean sent=signal(host,key);
  long until=SystemClock.elapsedRealtime()+16000;
  for(int attempt=0;;attempt++){
   try{
    byte[] reply=Vault.read(vault.request(host,"wake/open",key,null,-1,-1).getInputStream(),4096);
    vault.acceptPing(host,key,reply);
    endpoint=host;last=SystemClock.elapsedRealtime();return;
   }catch(IOException e){
    String message=String.valueOf(e.getMessage());
    if(message.startsWith("目录"))return; // Older manually started PC.
    if(!sent||message.startsWith("请用")||e instanceof javax.net.ssl.SSLException)throw e;
    if(attempt>=12||SystemClock.elapsedRealtime()>=until)throw new IOException("请检查电脑是否已登录并开启待命，以及局域网或 Tailscale 是否互通");
    Thread.sleep(350);
    if(attempt==3)signal(host,key);
   }
  }
 }
}
