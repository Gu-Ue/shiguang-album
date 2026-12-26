package org.shiguang.album;

/** Distance and velocity thresholds are in viewport fractions and dp/ms. */
final class HomeSwipe {
 private HomeSwipe(){}
 static int target(int current,float dx){
  return target(current,dx,ALL);
 }
 static final int AI=5, ALL=63;
 // Stable persisted bits. Keep management last in the visual order.
 static final int[] ORDER={0,1,2,3,AI,4};
 static final int FIXED=(1<<0)|(1<<1)|(1<<4)|(1<<AI); // 照片、相册、AI、管理
 static int valid(int pages){return pages>0&&pages<=ALL?pages|FIXED:ALL;}
 static boolean shown(int pages,int slot){return slot>=0&&slot<ORDER.length&&(pages&(1<<slot))!=0;}
 static int first(int pages){return Integer.numberOfTrailingZeros(valid(pages));}
 static int position(int pages,int slot){
  int pos=0;
  for(int i:ORDER)if(shown(pages,i)){if(i==slot)return pos;pos++;}
  return -1;
 }
 static int target(int current,float dx,int pages){
  if(dx==0||!shown(pages,current))return -1;
  int direction=dx<0?1:-1;
  int wanted=position(pages,current)+direction,pos=0;
  for(int i:ORDER)if(shown(pages,i)&&pos++==wanted)return i;
  return -1;
 }
 static boolean commit(float fraction,int width,float density,long elapsedMs){
  if(width<=0||density<=0)return false;
  float distance=fraction*width/density;
  return fraction>=.30f||(distance>42&&distance>.65f*elapsedMs);
 }
}
