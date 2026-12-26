package org.shiguang.album;
import android.view.*;
import android.graphics.*;
final class NavIcon extends View{
 final int type;final Paint p=new Paint(Paint.ANTI_ALIAS_FLAG);
 final Path line=new Path();
 NavIcon(Main m,int type,boolean active){
  super(m);this.type=type;highlight(m,active);
  p.setStrokeCap(Paint.Cap.ROUND);p.setStrokeJoin(Paint.Join.ROUND);p.setStyle(Paint.Style.STROKE);
  if(type==0){line.moveTo(4,18);line.lineTo(9,13);line.lineTo(12,16);line.lineTo(16,11);line.lineTo(21,16);}
  if(type==3){line.moveTo(5,4);line.lineTo(19,4);line.lineTo(19,21);line.lineTo(12,16);line.lineTo(5,21);line.close();}
 }
 void spark(Canvas c,float x,float y,float r){
  line.reset();line.moveTo(x,y-r);
  line.quadTo(x+r*.1f,y-r*.1f,x+r,y);line.quadTo(x+r*.1f,y+r*.1f,x,y+r);
  line.quadTo(x-r*.1f,y+r*.1f,x-r,y);line.quadTo(x-r*.1f,y-r*.1f,x,y-r);
  c.drawPath(line,p);
 }
 void highlight(Main m,boolean active){
  p.setColor(active?(m.aurora?Color.WHITE:m.green):m.muted);p.setStrokeWidth(active?2.1f:1.75f);invalidate();
 }
 protected void onDraw(Canvas c){
  c.save();c.scale(getWidth()/24f,getHeight()/24f);
  if(type==0){c.drawRoundRect(3,3,21,21,4,4,p);c.drawCircle(9,9,1.5f,p);}
  if(type==0||type==3)c.drawPath(line,p);
  if(type==1){c.drawRoundRect(3,8,21,21,3,3,p);c.drawLine(6,4,18,4,p);}
  if(type==2){c.drawCircle(12,8,4,p);c.drawArc(4,14,20,26,180,180,false,p);}
  if(type==HomeSwipe.AI){spark(c,10,13,8);spark(c,18,5,3);}
  if(type==4)for(int i=3;i<=14;i+=11)for(int j=3;j<=14;j+=11)c.drawRoundRect(i,j,i+7,j+7,2,2,p);
  c.restore();
 }
}
