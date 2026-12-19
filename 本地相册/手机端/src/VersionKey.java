package org.shiguang.album;

import java.io.IOException;

final class VersionKey {
 static String preview(String tag,String version)throws IOException{
  if(!tag.matches("[0-9a-f]{32}"))throw new IOException("预览目录格式错误");
  // Only legacy offline catalogs lack the field entirely.
  if(version==null)return tag;
  if(!version.matches("[0-9a-f]{32}"))throw new IOException("文件版本缺失，请重新扫描同步");
  return tag+"-"+version;
 }
 static void check(int selected,int verified,boolean current)throws IOException{
  int bad=current?selected-verified:selected;
  if(selected<=0||bad!=0)throw new IOException("冲突 "+Math.max(0,bad)+" 项，整批未提交。请刷新后重新选择");
 }
}
