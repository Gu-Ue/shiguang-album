package org.shiguang.album;

public final class PhotoFilterTest {
 static int n;
 static void check(boolean condition){
  if(!condition)throw new AssertionError("case "+(n+1));
  n++;
 }
 public static void main(String[] args){
  check(PhotoFilter.screen("Screenshot_20250123.jpg","Camera"));
  check(PhotoFilter.screen("截屏2025-01-02.png","下载"));
  check(PhotoFilter.screen("IMG_1.jpg","DCIM/ScreenShots"));
  check(PhotoFilter.screen("IMG_1.jpg","屏幕截图"));
  check(!PhotoFilter.screen("MyScreenshot_1.jpg","Pictures"));
  check(!PhotoFilter.screen("IMG.jpg","Screenshots backup"));
  check(PhotoFilter.lift(5,-50,10));
  check(!PhotoFilter.lift(42,-50,10));
  check(!PhotoFilter.lift(0,90,10));
  check(!PhotoFilter.lift(1,-3,10));
  check(!PhotoFilter.reveal(66,820,1));
  check(PhotoFilter.reveal(82,820,1));
  check(PhotoFilter.reveal(84,600,1.25f));
  System.out.println("PhotoFilter passed "+n);
 }
}
