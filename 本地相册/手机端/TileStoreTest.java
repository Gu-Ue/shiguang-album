package org.shiguang.album;

import java.io.*;
import java.nio.file.Files;
import java.util.*;

public class TileStoreTest {
 static String key(int n){return String.format(Locale.ROOT,"%032x-%032x",42,n);}
 static void check(boolean value){if(!value)throw new AssertionError();}
 public static void main(String[] args)throws Exception{
  File d=Files.createTempDirectory("tiny-test-").toFile(),f=new File(d,"preview.cache");
  byte[] source=new byte[TileStore.SLOT],out=new byte[source.length];new Random(5).nextBytes(source);
  try{
   try(TileStore store=new TileStore(f,3)){
    check(store.read(key(1),out)==0);
    store.put(key(1),source,40,30,2400);store.put(key(2),source,40,30,2400);
    check(store.read(key(1),out)==(40<<8|30)&&out[567]==source[567]);
    check(store.read(key(3),out)==0);
    store.put(key(4),source,80,40,6400);
    check(store.read(key(4),out)==0&&store.read(key(1).substring(0,32),out)==0);
   }
   try(TileStore store=new TileStore(f,3)){
    check(store.read(key(2),out)!=0);
    store.put(key(3),source,40,30,2400);
    store.put(key(4),source,40,30,2400);
    check(store.read(key(1),out)==0&&store.read(key(4),out)!=0);
    check(f.length()<=3L*(TileStore.RECORD+TileStore.SLOT));
   }
   try(RandomAccessFile file=new RandomAccessFile(f,"rw")){
    file.seek(TileStore.RECORD*3+10);file.write(source[10]^255);
   }
   try(TileStore store=new TileStore(f,3)){
    check(store.read(key(4),out)==0);
    check(store.read(key(2),out)!=0);
   }
   try(RandomAccessFile file=new RandomAccessFile(f,"rw")){file.setLength(8);}
   try(TileStore store=new TileStore(f,3)){check(store.read(key(2),out)==0);}
   System.out.println("TileStore passed: persisted, versioned, bounded, corrupted and truncated data");
  }finally{f.delete();d.delete();}
 }
}
