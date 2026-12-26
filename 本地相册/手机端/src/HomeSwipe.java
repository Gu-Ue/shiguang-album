package org.shiguang.album;

/** Distance and velocity thresholds are in viewport fractions and dp/ms. */
final class HomeSwipe {
 private HomeSwipe(){}
 static int target(int current,float dx){
  return target(current,dx,ALL);
 }
 static final int ALL=31;
 static final int FIXED=(1<<0)|(1<<1)|(1<<4); // 照片、相册、管理
 static int valid(int pages){return pages>0&&pages<=ALL?pages|FIXED:ALL;}
 static boolean shown(int pages,int slot){return slot>=0&&slot<5&&(pages&(1<<slot))!=0;}
 static int first(int pages){return Integer.numberOfTrailingZeros(valid(pages));}
 static int position(int pages,int slot){
  return shown(pages,slot)?Integer.bitCount(pages&((1<<slot)-1)):-1;
 }
 static int target(int current,float dx,int pages){
  if(dx==0||!shown(pages,current))return -1;
  int direction=dx<0?1:-1;
  for(int i=current+direction;i>=0&&i<5;i+=direction)if(shown(pages,i))return i;
  return -1;
 }
 static boolean commit(float fraction,int width,float density,long elapsedMs){
  if(width<=0||density<=0)return false;
  float distance=fraction*width/density;
  return fraction>=.30f||(distance>42&&distance>.65f*elapsedMs);
 }
}
