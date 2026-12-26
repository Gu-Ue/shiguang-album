package org.shiguang.album;

import java.io.IOException;

final class VersionKey {
 static boolean hex(String value,int length){
  if(value==null||value.length()!=length)return false;
  for(int i=0;i<length;i++){
   char c=value.charAt(i);
   if((c<'0'||c>'9')&&(c<'a'||c>'f'))return false;
  }
  return true;
 }
 static String preview(String tag,String version)throws IOException{
  if(!hex(tag,32))throw new IOException("预览目录格式错误");
  // Only legacy offline catalogs lack the field entirely.
  if(version==null)return tag;
  if(!hex(version,32))throw new IOException("文件版本缺失，请重新扫描同步");
  return tag+"-"+version;
 }
 static String display(String original,String saved)throws IOException{
  if(saved.isEmpty())return original;
  if(original.length()!=65||!saved.matches("[a-f0-9]{32}-(basic|balanced|strong|archive|denoise)"))
   throw new IOException("增强版本信息无效，请重新同步");
  return original+"~"+saved;
 }
 static void check(int selected,int verified,boolean current)throws IOException{
  int bad=current?selected-verified:selected;
  if(selected<=0||bad!=0)throw new IOException("冲突 "+Math.max(0,bad)+" 项，整批未提交。请刷新后重新选择");
 }
}
