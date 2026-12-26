package org.shiguang.album;

import java.io.IOException;
import java.util.Collections;

public class VersionKeyTest {
 public static void main(String[] args)throws Exception{
  String a=String.join("",Collections.nCopies(32,"a"));
  String b=a.replace('a','b');
  if(!VersionKey.preview(a,null).equals(a)||VersionKey.preview(a,a).equals(VersionKey.preview(a,b)))throw new AssertionError();
  for(String s:new String[]{"","../","short"})try{VersionKey.preview(a,s);throw new AssertionError();}catch(IOException expected){}
  String key=VersionKey.preview(a,b);
  if(!VersionKey.display(key,"").equals(key)||!VersionKey.display(key,a+"-strong").equals(key+"~"+a+"-strong"))throw new AssertionError();
  for(String bad:new String[]{"../","fake",a+"-bad"})try{VersionKey.display(key,bad);throw new AssertionError();}catch(IOException expected){}
  VersionKey.check(4,4,true);
  for(int[] row:new int[][]{{3,1,1},{3,3,0},{0,0,1}}){
   try{VersionKey.check(row[0],row[1],row[2]!=0);throw new AssertionError();}
   catch(IOException expected){if(!expected.getMessage().contains("整批未提交"))throw new AssertionError();}
  }
  System.out.println("VersionKey PASS");
 }
}
