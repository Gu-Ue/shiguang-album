package org.shiguang.album;

/** Distance and velocity thresholds are in viewport fractions and dp/ms. */
final class HomeSwipe {
 private HomeSwipe(){}
 static int target(int current,float dx){
  int next=current+(dx<0?1:-1);
  return dx==0||next<0||next>4?-1:next;
 }
 static boolean commit(float fraction,int width,float density,long elapsedMs){
  if(width<=0||density<=0)return false;
  float distance=fraction*width/density;
  return fraction>=.30f||(distance>42&&distance>.65f*elapsedMs);
 }
}
