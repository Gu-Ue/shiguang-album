package org.shiguang.album;

public class HomeSwipeTest {
 static void check(boolean value){if(!value)throw new AssertionError();}
 public static void main(String[] args){
  check(HomeSwipe.target(0,20)==-1);
  check(HomeSwipe.target(4,-20)==-1);
  check(HomeSwipe.target(2,0)==-1);
  for(int i=0;i<4;i++){
   check(HomeSwipe.target(i,-20)==i+1);
   check(HomeSwipe.target(i+1,20)==i);
  }
  for(int scale:new int[]{1,2,3,4}){
   check(HomeSwipe.commit(.31f,360*scale,scale,800));
   check(!HomeSwipe.commit(.29f,360*scale,scale,800));
   check(HomeSwipe.commit(.18f,360*scale,scale,70));
   check(!HomeSwipe.commit(.09f,360*scale,scale,20));
  }
  System.out.println("HomeSwipe OK");
 }
}
