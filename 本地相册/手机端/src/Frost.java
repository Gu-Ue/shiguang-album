package org.shiguang.album;

import android.graphics.*;
import android.graphics.drawable.GradientDrawable;

/** Fixed, softly diffused glass artwork. Never samples the user's gallery. */
final class Frost {
 private Frost(){}
 static GradientDrawable sheet(Main m,int radius,int opacity){
  int rgb=m.night?0x262529:0xfbfaf8;
  int top=Math.min(255,opacity+18);
  GradientDrawable d=new GradientDrawable(GradientDrawable.Orientation.TL_BR,new int[]{
   (top<<24)|(m.night?0x39383c:0xffffff),(opacity<<24)|rgb,((opacity+5)<<24)|(m.night?0x222125:0xf2f1ef)});
  d.setCornerRadius(m.dp(radius));
  d.setStroke(Math.max(1,m.dp(1)),m.night?0x22ffffff:0x90ffffff);
  return d;
 }
 static GradientDrawable chip(Main m,int radius){
  GradientDrawable d=new GradientDrawable(GradientDrawable.Orientation.TL_BR,m.night?
    new int[]{0xd35b5a5f,0xb6414045}:new int[]{0xf4ffffff,0xe2e9e8e6});
  d.setCornerRadius(m.dp(radius));d.setStroke(Math.max(1,m.dp(1)),m.night?0x2affffff:0x97ffffff);
  return d;
 }
 static Bitmap artwork(boolean dark){
  // A low resolution field, composited once. Two small separable blur passes
  // soften the folds without allocating any intermediates during scrolling.
  final int w=216,h=384;
  Bitmap map=Bitmap.createBitmap(w,h,Bitmap.Config.ARGB_8888);
  Canvas c=new Canvas(map);
  int[] tones=dark?new int[]{0xff1d252a,0xff806a5d,0xff344852,0xff5c524e,0xff30454e}
                  :new int[]{0xffdceaf7,0xffb2c8cb,0xff9fb9d3,0xffd4d3ce,0xffb4c6ca};
  c.drawColor(tones[0]);
  Paint p=new Paint(Paint.ANTI_ALIAS_FLAG);
  float[][] stops={{.05f,.03f,.76f},{.8f,.14f,.69f},{1f,.54f,.76f},{.2f,1f,.85f}};
  for(int i=0;i<4;i++){
   float[] g=stops[i];
   p.setShader(new RadialGradient(w*g[0],h*g[1],w*g[2],tones[i+1],tones[i+1]&0xffffff,Shader.TileMode.CLAMP));
   c.drawPaint(p);
  }
  p.setShader(null);
  Path top=new Path();top.moveTo(-6,119);top.cubicTo(70,115,106,5,225,70);
  Path base=new Path();base.moveTo(-5,220);base.cubicTo(75,355,190,190,225,280);
  p.setStyle(Paint.Style.STROKE);p.setStrokeWidth(19);
  p.setColor(dark?0x52c2dcff:0xadffffff);c.drawPath(top,p);c.drawPath(base,p);
  int[] pixels=new int[w*h],tmp=new int[w*h];
  map.getPixels(pixels,0,w,0,0,w,h);
  for(int i=0;i<2;i++){
   blur(pixels,tmp,w,h,1,w);
   blur(tmp,pixels,h,w,w,1);
  }
  map.setPixels(pixels,0,w,0,0,w,h);
  p.setStrokeWidth(.75f);p.setColor(dark?0x42c6e4ff:0xb3ffffff);c.drawPath(top,p);c.drawPath(base,p);
  c.drawColor(dark?0x8f181b1d:0x80fbfeff);
  return map;
 }
 private static void blur(int[] src,int[] dst,int length,int lines,int dx,int dy){
  final int r=7,n=2*r+1;
  for(int j=0;j<lines;j++){
   int pos=j*dy,red=0,green=0,blue=0;
   for(int k=-r;k<=r;k++){
    int v=src[pos+Math.max(k,0)*dx];red+=(v>>16)&255;green+=(v>>8)&255;blue+=v&255;
   }
   for(int x=0;x<length;x++){
    dst[pos+x*dx]=0xff000000|((red/n)<<16)|((green/n)<<8)|(blue/n);
    int a=src[pos+Math.max(0,x-r)*dx],b=src[pos+Math.min(length-1,x+r+1)*dx];
    red+=((b>>16)&255)-((a>>16)&255);green+=((b>>8)&255)-((a>>8)&255);blue+=(b&255)-(a&255);
   }
  }
 }
}
