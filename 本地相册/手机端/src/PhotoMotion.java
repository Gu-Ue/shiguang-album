package org.shiguang.album;

/** Coordinates are measured from the centre of the stage, relative to fit-to-screen. */
final class PhotoMotion {
 static final float MIN=.34f, MAX=12f, EXIT=.76f;
 float scale=1, x, y;
 private float previousSpan,focusX,focusY;
 private boolean startedZoomed;
 // Lock the dominant gesture. Finger spacing often changes while turning.
 private float startAngle,twistSpan,angleDelta;
 private boolean zoomOnly,rotating;
 void beginTwist(float angle,float span){
  startAngle=angle;twistSpan=span;angleDelta=0;zoomOnly=rotating=false;
 }
 void twist(float angle,float span){
  if(zoomOnly||twistSpan<=0)return;
  float delta=(angle-startAngle+540)%360-180;
  if(!rotating){
   float ratio=span/twistSpan;
   if(ratio<.45f||ratio>2f||(Math.abs(delta)<14&&(ratio<.73f||ratio>1.4f))){
    zoomOnly=true;return;
   }
   rotating=Math.abs(delta)>=16;
  }
  if(rotating&&span>twistSpan*.25f)angleDelta=delta;
 }
 boolean turning(float minSpan){return rotating&&twistSpan>=minSpan;}
 float previewAngle(){return angleDelta;}
 int quarterTurn(float minSpan){
  if(!turning(minSpan)||Math.abs(angleDelta)<35)return 0;
  return (angleDelta>0?1:-1)*(Math.abs(angleDelta)>=135?2:1);
 }
 void begin(float span,float fx,float fy){
  previousSpan=span;focusX=fx;focusY=fy;
  startedZoomed=scale>1.05f;
 }
 void pinch(float span,float fx,float fy){
  if(previousSpan>0 && span>=0){
   float next=clamp(scale*span/previousSpan,MIN,MAX);
   float ratio=next/scale;
   // Keep the point between the fingers under the moving midpoint.
   x=fx+(x-focusX)*ratio;
   y=fy+(y-focusY)*ratio;
   scale=next;
  }
  previousSpan=span;focusX=fx;focusY=fy;
 }
 void constrain(float width,float height,float fitWidth,float fitHeight){
  // Allow a small amount of movement as the background is revealed.
  float extra=Math.max(0,1-scale);
  float maxX=Math.max(0,(fitWidth*scale-width)*.5f)+width*extra*.5f;
  float maxY=Math.max(0,(fitHeight*scale-height)*.5f)+height*extra*.5f;
  x=clamp(x,-maxX,maxX);y=clamp(y,-maxY,maxY);
 }
 boolean dismiss(boolean cancelled){
  return !cancelled && scale<=(startedZoomed?.62f:EXIT);
 }
 float reveal(){return clamp((1-scale)/.52f,0,1);}
 void reset(){scale=1;x=y=previousSpan=0;startedZoomed=false;}
 static float clamp(float v,float low,float high){return Math.max(low,Math.min(high,v));}
}
