package org.shiguang.album;
import android.view.*;
import android.graphics.*;
final class NavIcon extends View{
 final int type;final Paint p=new Paint(Paint.ANTI_ALIAS_FLAG);
 NavIcon(Main m,int type,boolean active){super(m);this.type=type;p.setColor(active?m.green:m.muted);p.setStrokeWidth(active?2.1f:1.75f);p.setStrokeCap(Paint.Cap.ROUND);p.setStrokeJoin(Paint.Join.ROUND);p.setStyle(Paint.Style.STROKE);}
 protected void onDraw(Canvas c){
  c.save();c.scale(getWidth()/24f,getHeight()/24f);
  if(type==0){c.drawRoundRect(3,3,21,21,4,4,p);c.drawCircle(9,9,1.5f,p);Path line=new Path();line.moveTo(4,18);line.lineTo(9,13);line.lineTo(12,16);line.lineTo(16,11);line.lineTo(21,16);c.drawPath(line,p);}
  if(type==1){c.drawRoundRect(3,8,21,21,3,3,p);c.drawLine(6,4,18,4,p);}
  if(type==2){c.drawCircle(12,8,4,p);c.drawArc(4,14,20,26,180,180,false,p);}
  if(type==3){Path b=new Path();b.moveTo(5,4);b.lineTo(19,4);b.lineTo(19,21);b.lineTo(12,16);b.lineTo(5,21);b.close();c.drawPath(b,p);}
  if(type==4)for(int i:new int[]{3,14})for(int j:new int[]{3,14})c.drawRoundRect(i,j,i+7,j+7,2,2,p);
  c.restore();
 }
}
