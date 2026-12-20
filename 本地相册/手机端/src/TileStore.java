package org.shiguang.album;

import java.io.*;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.util.*;
import java.util.zip.CRC32;

/**
 * Optional app-cache file for the smallest previews. One directory read on open,
 * one seek per hit. The 65-byte key binds both the source and its revision.
 * Incomplete writes, stale versions and unavailable storage are cache misses.
 */
final class TileStore implements Closeable {
 static final int LIMIT=8192, SLOT=3328, RECORD=80;
 final File path;
 private final int limit;
 private RandomAccessFile file;
 private final Map<String,Integer> byKey=new HashMap<>();
 private final String[] keys;
 private final byte[] meta;
 private final ByteBuffer index;
 private final CRC32 crc=new CRC32();
 private int hand;
 private long serial;
 private boolean unavailable;
 TileStore(File file){this(file,LIMIT);}
 TileStore(File path,int limit){
  this.path=path;this.limit=limit;
  keys=new String[limit];meta=new byte[RECORD*limit];index=ByteBuffer.wrap(meta);
 }
 private boolean open()throws IOException{
  if(unavailable)return false;
  if(file!=null)return true;
  if(path.getParentFile().getUsableSpace()<48L*1024*1024&&!path.exists()){
   unavailable=true;return false;
  }
  file=new RandomAccessFile(path,"rw");
  if(file.length()<meta.length||file.length()>meta.length+(long)limit*SLOT){
   file.setLength(0);return true;
  }
  file.readFully(meta);
  for(int slot=0;slot<limit;slot++){
   int p=slot*RECORD;
   long seq=index.getLong(p);
   if(seq<=0||seq==Long.MAX_VALUE||meta[p+40]!='-')continue;
   String key=new String(meta,p+8,65,StandardCharsets.US_ASCII);
   Integer old=byKey.get(key);
   if(old==null||index.getLong(old*RECORD)<seq)byKey.put(key,slot);
   keys[slot]=key;
   if(seq>serial){serial=seq;hand=(slot+1)%limit;}
  }
  return true;
 }
 private int checksum(int p,byte[] pixels,int n){
  crc.reset();crc.update(meta,p+8,67);crc.update(pixels,0,n);
  return (int)crc.getValue();
 }
 private static int size(int w,int h){return ((w*2+3)&~3)*h;}
 // Returns packed width and height, or 0. Never return unverified bytes.
 synchronized int read(String key,byte[] pixels){
  if(key.length()!=65||pixels.length<SLOT)return 0;
  try{
   if(!open())return 0;
   Integer slot=byKey.get(key);if(slot==null)return 0;
   int p=slot*RECORD,w=meta[p+73]&255,h=meta[p+74]&255,n=size(w,h);
   if(w>0&&h>0&&w<=40&&h<=40&&n<=SLOT){
    file.seek(meta.length+(long)slot*SLOT);
    try{
     file.readFully(pixels,0,n);
     if(checksum(p,pixels,n)==index.getInt(p+76))return (w<<8)|h;
    }catch(EOFException ignored){}
   }
   byKey.remove(key);return 0;
  }catch(IOException|SecurityException e){close();unavailable=true;return 0;}
 }
 synchronized void put(String key,byte[] pixels,int w,int h,int bytes){
  if(key.length()!=65||key.charAt(32)!='-'||w<=0||h<=0||w>40||h>40
      ||bytes!=size(w,h)||bytes>SLOT||bytes>pixels.length)return;
  try{
   if(!open()||byKey.containsKey(key))return;
   if((hand&127)==0&&path.getParentFile().getUsableSpace()<24L*1024*1024)return;
   int slot=hand,p=slot*RECORD;
   if(keys[slot]!=null)byKey.remove(keys[slot],slot);
   index.putLong(p,++serial);
   for(int i=0;i<65;i++)meta[p+8+i]=(byte)key.charAt(i);
   meta[p+73]=(byte)w;meta[p+74]=(byte)h;
   index.putInt(p+76,checksum(p,pixels,bytes));
   // Publish the directory record last. No per-item sync required for a disposable cache.
   file.seek(meta.length+(long)slot*SLOT);file.write(pixels,0,bytes);
   file.seek(p);file.write(meta,p,RECORD);
   keys[slot]=key;byKey.put(key,slot);hand=(hand+1)%limit;
  }catch(IOException|SecurityException e){close();unavailable=true;}
 }
 public synchronized void close(){
  if(file!=null)try{file.close();}catch(IOException ignored){}
  file=null;byKey.clear();Arrays.fill(keys,null);serial=0;hand=0;
 }
}
