package org.shiguang.album;

import android.graphics.*;
import android.view.View;

/** Isolated, read-only sample. No gallery IDs, network requests or permission prompts. */
final class AlbumLesson extends View {
 private final Main app;
 private final Paint paint=new Paint(Paint.ANTI_ALIAS_FLAG);
 private final Path shape=new Path();
 private final Ui.Symbol select,search,tune;
 private final RectF target=new RectF();
 private int page;
 private boolean chosen;
 private final float d;
 private static final int[] SKY={0xff89ceeb,0xfff7b48a,0xffb8c9f0,0xff97c9bc,0xffedc398,0xff879ace};
 private static final int[] RIDGE={0xff457698,0xff9b5164,0xff5166a6,0xff3d7770,0xffb37850,0xff314675};
 AlbumLesson(Main m){
  super(m);app=m;d=getResources().getDisplayMetrics().density;
  select=new Ui.Symbol(m,"multiSelect",22,m.green);
  search=new Ui.Symbol(m,"search",22,m.fg);
  tune=new Ui.Symbol(m,"tune",22,m.fg);
  setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_NO);
 }
 void display(int n,boolean picked){
  page=n;chosen=picked;invalidate();
 }
 private void updateTarget(){
  float w=getWidth(),h=getHeight();
  float side=Math.min((w-32*d)/3,(h-160*d)/2);
  switch(page){
   case 0: target.set(w-60*d,8*d,w-16*d,52*d);break;
   case 1: target.set(w/2-side/2,90*d,w/2+side/2,90*d+side);break;
   case 2: target.set(w/2-68*d,h-69*d,w/2+48*d,h-21*d);break;
   case 3: target.set(w/2-Math.min(154*d,w/2-24*d),h-165*d,w/2+Math.min(154*d,w/2-24*d),h-111*d);break;
   default: target.set(w/2-119*d,66*d,w/2+119*d,138*d);
  }
 }
 void focus(RectF out){updateTarget();out.set(target);}
 private void label(Canvas drawCanvas,String text,float x,float y,int size,int color,boolean bold){
  paint.setColor(color);paint.setStyle(Paint.Style.FILL);
  paint.setTextSize(d*size);paint.setFakeBoldText(bold);
  paint.setTextAlign(Paint.Align.CENTER);
  drawCanvas.drawText(text,x,y-(paint.ascent()+paint.descent())/2,paint);
  paint.setFakeBoldText(false);
 }
 private void symbol(Canvas c,Ui.Symbol icon,float x,float y){
  int r=app.dp(11);
  icon.setBounds((int)x-r,(int)y-r,(int)x+r,(int)y+r);icon.draw(c);
 }
 View landscape(int index){
  return new View(getContext()){
   @Override protected void onDraw(Canvas c){
    float side=Math.min(getWidth(),getHeight());
    scene(c,(getWidth()-side)/2,(getHeight()-side)/2,side,index);
   }
  };
 }
 private void scene(Canvas c,float x,float y,float side,int index){
  int i=index%SKY.length;
  c.save();c.translate(x,y);c.scale(side,side);
  c.clipRect(0,0,1,1);
  c.drawColor(SKY[i]);paint.setStyle(Paint.Style.FILL);
  paint.setColor(0xffffedbe);c.drawCircle(i%2==0?.26f:.72f,.27f,.118f,paint);
  shape.rewind();shape.moveTo(0,.65f);shape.lineTo(.35f,.24f+i*.034f);
  shape.lineTo(.58f,.51f);shape.lineTo(.8f,.38f);shape.lineTo(1,.64f);
  shape.lineTo(1,1);shape.lineTo(0,1);shape.close();
  paint.setColor(RIDGE[i]);c.drawPath(shape,paint);
  paint.setColor(0x55ffffff);c.drawRect(0,.69f,1,1,paint);
  paint.setColor(0xaffff5cd);
  for(int j=0;j<4;j++)c.drawRect(.64f+j*.023f,.73f+j*.05f,.81f-j*.014f,.742f+j*.05f,paint);
  shape.rewind();shape.moveTo(0,.52f);shape.lineTo(.54f,.87f);shape.lineTo(.32f,1);shape.lineTo(0,1);shape.close();
  paint.setColor(0x94072133);c.drawPath(shape,paint);c.restore();
 }
 @Override protected void onDraw(Canvas c){
  updateTarget();
  float w=getWidth(),h=getHeight(),side=Math.min((w-32*d)/3,(h-160*d)/2);
  c.drawColor(app.surface);
  label(c,page==4?"我的相册":page==0?"示例图库":chosen?"已选 1 张":"选择照片",68*d,30*d,21,app.fg,true);
  if(page==4){
   scene(c,w/2-108*d,73*d,58*d,1);
   label(c,"周末旅行",w/2+15*d,90*d,17,app.fg,true);
   label(c,"1 张示例照片",w/2+15*d,116*d,13,app.muted,false);
   return;
  }
  if(page==0){
   symbol(c,search,w-126*d,30*d);symbol(c,tune,w-82*d,30*d);symbol(c,select,w-38*d,30*d);
  }
  label(c,"12 月 15 日",62*d,71*d,15,app.fg,true);
  if(side>0){
   c.save();c.clipRect(0,90*d,w,h-88*d);
   for(int row=0;90*d+row*(side+4*d)<h-88*d;row++){
    for(int col=0;col<3;col++){
     float x=w/2-side/2+(col-1)*(side+4*d),y=90*d+row*(side+4*d);
     scene(c,x,y,side,row*3+col);
     if(page>0){
      boolean picked=chosen&&row==0&&col==1;
      paint.setColor(picked?app.green:0x68000000);c.drawCircle(x+16*d,y+16*d,10*d,paint);
      paint.setStyle(Paint.Style.STROKE);paint.setStrokeWidth(1.5f*d);paint.setColor(Color.WHITE);
      c.drawCircle(x+16*d,y+16*d,10*d,paint);
      if(picked){
       paint.setColor(Color.luminance(app.green)>.5?Color.BLACK:Color.WHITE);
       c.drawLine(x+11*d,y+16*d,x+15*d,y+20*d,paint);c.drawLine(x+15*d,y+20*d,x+22*d,y+12*d,paint);
      }
      paint.setStyle(Paint.Style.FILL);
     }
    }
   }
   c.restore();
  }
  if(page==1||page==2){
   paint.setColor(app.pale);c.drawRoundRect(12*d,h-78*d,w-12*d,h-12*d,28*d,28*d,paint);
   label(c,"加入相册",w/2-10*d,h-45*d,15,chosen?app.fg:app.muted,false);
   label(c,"添加保留",w-66*d,h-45*d,14,app.muted,false);
  }
  if(page==3){
   paint.setColor(app.surface);c.drawRoundRect(0,h-280*d,w,h+20*d,24*d,24*d,paint);
   label(c,"加入相册",w/2,h-247*d,18,app.fg,true);
   label(c,"＋ 新建相册",w/2,h-193*d,15,app.muted,false);
   label(c,"周末旅行",w/2,h-138*d,17,app.fg,true);
   label(c,"夏日海边",w/2,h-83*d,15,app.fg,false);
  }
 }
}
