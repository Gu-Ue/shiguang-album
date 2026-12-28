package org.shiguang.album;

import org.junit.Test;
import static org.junit.Assert.*;

public class PreviewBufferTest {
 @Test public void shorterReadCannotReuseOldJpegTrailer() throws Exception {
  Vault.PreviewBuffer input=new Vault.PreviewBuffer();
  byte[] first=input.bytes(128);
  first[126]=(byte)255;
  first[127]=(byte)217;
  byte[] next=input.bytes(64);
  assertSame(first,next);
  assertEquals(64,input.length);
  assertFalse(Vault.validPreview(next,input.length));
  assertFalse(Vault.validPreview(next,129));
  assertFalse(Vault.validPreview(next,3));
 }
 @Test public void oversizeDataIsNeverRetained() throws Exception {
  Vault.PreviewBuffer input=new Vault.PreviewBuffer();
  byte[] normal=input.bytes(2048);
  assertEquals(131073,input.bytes(131073).length);
  assertSame(normal,input.bytes(100));
  for(int n:new int[]{0,-1,2000001}){
   try { input.bytes(n);fail(); } catch(java.io.IOException expected){}
  }
 }
}
