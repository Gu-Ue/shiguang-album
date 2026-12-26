package org.shiguang.album;

public final class GuidePlacementTest {
 static void check(boolean b){if(!b)throw new AssertionError();}
 static GuidePlacement area(int w,int h,int l,int t,int r,int b){
  GuidePlacement a=GuidePlacement.fit(w,h,l,t,r,b,10,12,290,190);
  int right=a.left+a.width,bottom=a.top+a.height;
  check(a.left>=0&&a.top>=0&&right<=w&&bottom<=h&&a.width>0&&a.height>0);
  if(a.highlight)check(right+12<=l||a.left>=r+12||bottom+12<=t||a.top>=b+12);
  return a;
 }
 public static void main(String[] args){
  check(area(412,820,2,139,139,276).top==288);
  check(area(320,600,245,530,302,588).height==508);
  check(area(780,352,2,138,264,263).left==276);
  check(area(780,352,700,8,763,57).width==678);
  check(!area(320,480,0,0,0,0).highlight);
  check(!area(320,480,3,110,312,390).highlight);
  check(!area(360,600,-30,50,33,107).highlight);
  for(int w:new int[]{320,360,412,780})
   for(int h:new int[]{352,535,820})
    for(int x=0;x+42<=w;x+=21)
     for(int y=0;y+42<=h;y+=21)area(w,h,x,y,x+42,y+42);
  System.out.println("GuidePlacement OK");
 }
}
