package org.shiguang.album;

import java.util.Locale;

final class PhotoFilter {
 private PhotoFilter(){}
 static boolean screen(String name,String album){
  String leaf=album.substring(album.lastIndexOf('/')+1).toLowerCase(Locale.ROOT);
  if(leaf.equals("screenshots")||leaf.equals("screen shots")||leaf.equals("截屏")||leaf.equals("屏幕截图"))return true;
  String s=name.toLowerCase(Locale.ROOT);
  return s.startsWith("screenshot_")||s.startsWith("screenshot-")||s.startsWith("screenshot ")
      ||s.startsWith("screen shot ")||s.startsWith("屏幕截图")||s.startsWith("截屏");
 }
 static boolean lift(float dx,float dy,float slop){
  return -dy>slop&&-dy>Math.abs(dx)*1.35f;
 }
 static boolean reveal(float distance,float height,float density){
  return distance>=Math.min(82*density,height*.14f);
 }
}
