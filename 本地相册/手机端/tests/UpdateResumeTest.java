package org.shiguang.album;

import android.os.Looper;
import java.io.*;
import java.security.MessageDigest;
import java.util.UUID;
import java.util.concurrent.TimeUnit;
import org.json.JSONObject;
import org.junit.*;
import org.junit.runner.RunWith;
import org.robolectric.Robolectric;
import org.robolectric.RobolectricTestRunner;
import org.robolectric.Shadows;
import org.robolectric.annotation.*;
import static org.junit.Assert.*;

@RunWith(RobolectricTestRunner.class)
@Config(sdk=33,manifest=Config.NONE)
@LooperMode(LooperMode.Mode.PAUSED)
public class UpdateResumeTest {
 Main m; AppUpdate u;
 final byte[] data={7,8,9};
 JSONObject json;
 @Before public void prepare()throws Exception{
  m=Robolectric.buildActivity(Main.class).create().get();
  m.jobs.submit(()->{}).get(5,TimeUnit.SECONDS);
  Shadows.shadowOf(Looper.getMainLooper()).idleFor(60,TimeUnit.MILLISECONDS);
  m.vault.pref.edit().putString("token","local-test").apply();
  u=m.updater;
  json=new JSONObject().put("package",m.getPackageName()).put("pin",Pin.VALUE).put("version","5.0.0")
   .put("size",3).put("code",900).put("sha256",Vault.hex(MessageDigest.getInstance("SHA-256").digest(data)))
   .put("offer","0123456789abcdef01234567");
 }
 void downloadComplete()throws Exception{
  u.available=new AppUpdate.Release(json,m.getPackageName());
  AppUpdate.folder(m).mkdirs();
  u.ready=new File(AppUpdate.folder(m),UUID.randomUUID()+".apk");
  AppUpdate.copy(new ByteArrayInputStream(data),u.ready,u.available);
  u.remember(u.ready,u.available);
  u.installPrompt();
  assertTrue(u.prompt.isShowing());
  u.prompt.dismiss();
 }
 @Test public void settingsRecreationRetainsVerifiedDownload()throws Exception{
  downloadComplete();
  AppUpdate recreated=new AppUpdate(m);
  assertEquals(u.ready,recreated.ready);
  assertEquals(u.available.sha,recreated.available.sha);
  assertEquals(u.available.offer,recreated.seen);
 }
 @Test public void expiredCacheCannotOpenSettings()throws Exception{
  downloadComplete();
  assertTrue(u.ready.setLastModified(System.currentTimeMillis()-3601000));
  u.installPrompt();assertFalse(u.prompt.isShowing());assertNull(u.ready);
 }
 @Test public void removedCacheCannotOpenSettings()throws Exception{
  downloadComplete();
  assertTrue(u.ready.delete());
  u.installPrompt();assertFalse(u.prompt.isShowing());assertNull(u.ready);
 }
 @Test public void rePairInvalidatesReady()throws Exception{
  downloadComplete();
  m.vault.pref.edit().putString("token","another-test").apply();
  u.installPrompt();assertNull(u.ready);assertFalse(u.prompt.isShowing());
 }
 @Test public void metadataDoesNotRound()throws Exception{
  for(Object n:new Object[]{3.25,4294967299L,"3",true}){
   try{new AppUpdate.Release(json.put("size",n),m.getPackageName());fail("accepted "+n);}
   catch(IOException expected){}
  }
 }
 @Test public void earlyTerminationLeavesNoPartialDownload()throws Exception{
  File f=File.createTempFile("update",".apk");
  try{AppUpdate.copy(new ByteArrayInputStream(new byte[]{7}),f,new AppUpdate.Release(json,m.getPackageName()));fail();}
  catch(IOException expected){assertFalse(f.exists());}
 }
 @Test public void installerReceivesOnlyOneReadGrant()throws Exception{
  downloadComplete();
  u.launchInstaller(u.ready);
  android.content.Intent i=Shadows.shadowOf(m).getNextStartedActivity();
  assertEquals(android.content.Intent.ACTION_VIEW,i.getAction());
  assertEquals(AppUpdate.MIME,i.getType());
  assertEquals("content",i.getData().getScheme());
  assertEquals(ShareFile.AUTH,i.getData().getAuthority());
  assertEquals(u.ready.getName(),i.getData().getLastPathSegment());
  assertEquals(1,i.getClipData().getItemCount());
  assertEquals(i.getData(),i.getClipData().getItemAt(0).getUri());
  assertEquals(android.content.Intent.FLAG_GRANT_READ_URI_PERMISSION,i.getFlags());
 }
 @Test public void sameLengthReplacementCannotBeInstalled()throws Exception{
  downloadComplete();
  File f=u.ready;
  try(FileOutputStream out=new FileOutputStream(f)){out.write(new byte[]{9,8,7});}
  assertTrue(u.validReady());
  u.install();
  for(int i=0;i<100&&u.verifying;i++){
   Thread.sleep(10);
   Shadows.shadowOf(Looper.getMainLooper()).idleFor(10,TimeUnit.MILLISECONDS);
  }
  assertFalse(u.verifying);assertNull(u.ready);assertFalse(f.exists());
  assertNull(Shadows.shadowOf(m).getNextStartedActivity());
  assertFalse(m.vault.pref.contains(AppUpdate.CACHE_KEY));
 }
 @Test public void progressThrottledDuringFragmentedTransfer()throws Exception{
  byte[] sample=new byte[2000];
  json.put("size",sample.length).put("sha256",Vault.hex(MessageDigest.getInstance("SHA-256").digest(sample)));
  java.util.List<Integer> seen=new java.util.ArrayList<>();
  ByteArrayInputStream input=new ByteArrayInputStream(sample){
   public int read(byte[] b,int off,int len){return super.read(b,off,Math.min(1,len));}
  };
  AppUpdate.verifyBytes(input,null,new AppUpdate.Release(json,m.getPackageName()),seen::add);
  assertEquals(20,seen.size());
  for(int i=0;i<20;i++)assertEquals((i+1)*5,seen.get(i).intValue());
 }
 @Test public void cacheDoesNotPersistPairingSecret()throws Exception{
  downloadComplete();
  String meta=m.vault.pref.getString(AppUpdate.CACHE_KEY,"");
  assertTrue(meta.contains(u.ready.getName()));
  assertFalse(meta.contains("local-test"));
  assertFalse(meta.contains(m.getCacheDir().getAbsolutePath()));
  assertTrue(u.ready.setLastModified(System.currentTimeMillis()+3600000));
  assertNull(new AppUpdate(m).ready);
 }
}
