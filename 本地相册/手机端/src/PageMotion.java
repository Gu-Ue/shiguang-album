package org.shiguang.album;

// The same state machine is exercised on the desktop without Android dependencies.
final class PageMotion {
 static final int WAIT=0, HORIZONTAL=1, BLOCKED=2;
 int mode=WAIT;
 float downX,downY,start,offset;
 void begin(float x,float y,boolean allow){
  downX=x;downY=y;start=offset;
  mode=!allow?BLOCKED:start!=0?HORIZONTAL:WAIT;
 }
 boolean drag(float x,float y,int slop,float span,boolean left,boolean right){
  float dx=x-downX,dy=y-downY;
  if(mode==WAIT){
   if(Math.max(Math.abs(dx),Math.abs(dy))<=slop)return false;
   if(Math.abs(dx)<1.2f*Math.abs(dy)){mode=BLOCKED;return false;}
   mode=HORIZONTAL;
   downX+=Math.signum(dx)*slop;
   dx=x-downX;
  }
  if(mode!=HORIZONTAL||span<=0)return false;
  float limit=.16f*span;
  float origin=start;
  if((start>0&&!left)||(start<0&&!right))
   origin=start/Math.max(.001f,1-Math.abs(start)/limit);
  float pos=origin+dx;
  if((pos>0&&!left)||(pos<0&&!right))pos=pos/(1+Math.abs(pos)/limit);
  offset=Math.max(-span,Math.min(span,pos));
  return true;
 }
 int destination(float speed,float span,float density,boolean left,boolean right){
  if(mode!=HORIZONTAL||span<=0||offset==0)return 0;
  int dir=offset<0?1:-1;
  if(dir<0?!left:!right)return 0;
  float along=speed*Math.signum(offset);
  if(along < -650*density)return 0;
  if(Math.abs(offset)>=.28f*span || (Math.abs(offset)>=12*density&&along>600*density))return dir;
  return 0;
 }
 int duration(float end,float speed,float span){
  float distance=Math.abs(end-offset);
  float ms=110+155*distance/Math.max(1,span);
  if((end-offset)*speed>0)ms=Math.min(ms,2100*distance/Math.abs(speed));
  return Math.round(Math.max(95,Math.min(265,ms)));
 }
 void reset(){mode=WAIT;offset=start=0;}
}
