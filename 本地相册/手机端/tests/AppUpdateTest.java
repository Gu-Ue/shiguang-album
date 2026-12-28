package org.shiguang.album;
import static org.junit.Assert.*;
import org.junit.*;
import org.junit.runner.RunWith;
import org.robolectric.RobolectricTestRunner;
import org.robolectric.annotation.Config;
import android.content.pm.*;
import java.io.*;
import java.security.MessageDigest;
import org.json.JSONObject;

@RunWith(RobolectricTestRunner.class)
@Config(sdk=33,manifest=Config.NONE)
public class AppUpdateTest {
 final byte[] data={1,2,3};
 JSONObject info()throws Exception{
  return new JSONObject().put("package","example").put("pin",Pin.VALUE).put("version","1.24.1")
   .put("size",3).put("code",72).put("sha256",Vault.hex(MessageDigest.getInstance("SHA-256").digest(data)));
 }
 PackageInfo pkg(int code,int key){
  PackageInfo p=new PackageInfo();p.packageName="example";p.versionName="1.24.1";p.setLongVersionCode(code);
  p.applicationInfo=new ApplicationInfo();
  android.content.pm.SigningInfo sign=new android.content.pm.SigningInfo();
  org.robolectric.Shadows.shadowOf(sign).setSignatures(new Signature[]{new Signature(new byte[]{(byte)key})});
  p.signingInfo=sign;return p;
 }
 @Test public void verifyCandidates()throws Exception{
  AppUpdate.Release r=new AppUpdate.Release(info(),"example");
  assertTrue(AppUpdate.matches(pkg(71,1),pkg(72,1),r));
  assertFalse(AppUpdate.matches(pkg(72,1),pkg(72,1),r));
  assertFalse(AppUpdate.matches(pkg(73,1),pkg(72,1),r));
  assertFalse(AppUpdate.matches(pkg(71,1),pkg(72,2),r));
  assertFalse(AppUpdate.matches(pkg(71,1),pkg(73,1),r));
  PackageInfo bad=pkg(72,1);bad.packageName="something.else";
  assertFalse(AppUpdate.matches(pkg(71,1),bad,r));
 }
 @Test public void invalidMetadata()throws Exception{
  for(JSONObject value:new JSONObject[]{info().put("pin","bad"),info().put("package","foreign"),
   info().put("size",AppUpdate.LIMIT+1),info().put("sha256","bad"),info().put("version","not a version")}){
   try{new AppUpdate.Release(value,"example");fail();}catch(IOException expected){}
  }
 }
 @Test public void exactBytesOnly()throws Exception{
  File f=File.createTempFile("pkg",".apk");
  try{
   AppUpdate.Release r=new AppUpdate.Release(info(),"example");
   AppUpdate.copy(new ByteArrayInputStream(data),f,r);assertEquals(data.length,f.length());
   for(byte[] b:new byte[][]{{1,2},{1,2,4},{1,2,3,4}}){
    try{AppUpdate.copy(new ByteArrayInputStream(b),f,r);fail();}catch(IOException expected){}
   }
  }finally{f.delete();}
 }
}