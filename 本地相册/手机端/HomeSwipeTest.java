package org.shiguang.album;

public class HomeSwipeTest {
 static void check(boolean value){if(!value)throw new AssertionError();}
 public static void main(String[] args){
  check(HomeSwipe.target(0,20)==-1);
  check(HomeSwipe.target(4,-20)==-1);
  check(HomeSwipe.target(2,0)==-1);
  for(int i=0;i<5;i++){
   check(HomeSwipe.target(HomeSwipe.ORDER[i],-20)==HomeSwipe.ORDER[i+1]);
   check(HomeSwipe.target(HomeSwipe.ORDER[i+1],20)==HomeSwipe.ORDER[i]);
  }
  for(int scale:new int[]{1,2,3,4}){
   check(HomeSwipe.commit(.31f,360*scale,scale,800));
   check(!HomeSwipe.commit(.29f,360*scale,scale,800));
   check(HomeSwipe.commit(.18f,360*scale,scale,70));
   check(!HomeSwipe.commit(.09f,360*scale,scale,20));
  }
  check(HomeSwipe.valid(0)==63&&HomeSwipe.valid(-1)==63&&HomeSwipe.valid(63)==63);
  for(int mask=1;mask<=63;mask++){
   int safe=HomeSwipe.valid(mask);
   check(safe==(mask|19)&&HomeSwipe.first(safe)==0);
   check(HomeSwipe.target(0,-1,safe)==1&&HomeSwipe.target(1,1,safe)==0);
   int last=-1,pos=0;
   for(int slot:HomeSwipe.ORDER){
    if((mask&(1<<slot))==0){check(HomeSwipe.position(mask,slot)==-1);continue;}
    check(HomeSwipe.position(mask,slot)==pos++);
    if(last!=-1)check(HomeSwipe.target(last,-1,mask)==slot);
    check(HomeSwipe.target(slot,1,mask)==last);last=slot;
   }
   check(HomeSwipe.target(last,-1,mask)==-1);
  }
  System.out.println("HomeSwipe OK 63 configurations");
 }
}
