package org.shiguang.album;

import android.graphics.*;
import android.graphics.drawable.*;
import android.view.*;
import android.widget.*;

/** Palette-aware controls shared by screens, sheets and dialogs. No Activity cache. */
final class Ui {
 private Ui(){}
 static GradientDrawable floating(Main m,int radius){
  if(m.frost)return Frost.sheet(m,radius,215);
  return m.fill((m.surface&0xffffff)|0xf2000000,radius);
 }
 static GradientDrawable panel(Main m,int radius){
  if(m.frost)return Frost.sheet(m,radius,232);
  if(!m.aurora)return m.fill(m.surface,radius);
  GradientDrawable d=new GradientDrawable(GradientDrawable.Orientation.TL_BR,
   new int[]{m.night?0xff222747:0xfff1f2ff,m.surface,m.surface});
  d.setCornerRadius(m.dp(radius));return d;
 }
 static int tint(Main m,int alpha){return (m.green&0xffffff)|(alpha<<24);}
 static final class Symbol extends Drawable {
  final Paint p=new Paint(Paint.ANTI_ALIAS_FLAG);
  final Path path=new Path();
  final int size;
  Symbol(Main m,String key,int sp,int color){
   size=m.dp(sp);p.setColor(color);p.setStyle(Paint.Style.STROKE);
   p.setStrokeWidth(1.8f);p.setStrokeJoin(Paint.Join.ROUND);p.setStrokeCap(Paint.Cap.ROUND);
   switch(key){
    case "next":line(9,5,16,12,9,19);break;
    case "back":line(11,5,4,12,11,19);line(4,12,20,12);break;
    case "down":line(5,9,12,16,19,9);break;
    case "up":line(5,15,12,8,19,15);break;
    case "more":p.setStyle(Paint.Style.FILL);for(int x=5;x<=19;x+=7)circle(x,12,1.6f);break;
    case "plus":line(4,12,20,12);line(12,4,12,20);break;
    case "wand":
     line(3,18,15,6,18,9,6,21,3,18);line(12,9,15,12);
     line(6,3,6,8);line(3.5f,5.5f,8.5f,5.5f);line(18.5f,14,18.5f,19);line(16,16.5f,21,16.5f);break;
    case "tune":
     circle(8.5f,7,2.5f);line(3,7,6,7);line(11,7,21,7);
     circle(15.5f,17,2.5f);line(3,17,13,17);line(18,17,21,17);break;
    case "close":line(5,5,19,19);line(5,19,19,5);break;
    case "filmStrip":
     path.addRoundRect(3,4,21,20,2,2,Path.Direction.CW);line(7,4,7,20);line(17,4,17,20);
     line(3,9,7,9);line(17,9,21,9);line(3,15,7,15);line(17,15,21,15);line(7,12,17,12);break;
    case "original":
     line(9,4,4,4,4,9);line(15,4,20,4,20,9);line(4,15,4,20,9,20);line(20,15,20,20,15,20);
     line(9,9,4,4);line(15,15,20,20);break;
    case "still":
     path.addRoundRect(3,4,21,20,3,3,Path.Direction.CW);circle(8,9,1.4f);
     line(4,18,9,13,12,16,16,11,21,16);break;
    case "filmPlay":line(6,4,19,12,6,20,6,4);path.close();break;
    case "speaker":case "muted":
     line(3,9,7,9,12,5,12,19,7,15,3,15,3,9);
     if(key.equals("muted")){line(16,10,21,15);line(16,15,21,10);}
     else{path.addArc(9,7,18,17,-43,86);path.addArc(5,3,22,21,-43,86);}break;
    case "hintBusy":path.addArc(3,3,21,21,-60,265);break;
    case "hintZoom":circle(10,10,6.8f);line(15,15,21,21);line(7,10,13,10);line(10,7,10,13);break;
    case "hintAlert":circle(12,12,9);line(12,7,12,13);circle(12,16.5f,.35f);break;
    case "hintInfo":circle(12,12,9);circle(12,7.5f,.35f);line(12,11,12,17);break;
    case "previewPhoto":
     line(13,4,20,4,20,11);line(20,4,14,10);
     line(4,13,4,20,11,20);line(4,20,10,14);break;
    case "photoMarked":circle(12,12,9);line(7.5f,12,10.5f,15,16.5f,9);break;
    case "photoUnmarked":circle(12,12,9);break;
    case "check":line(4,12,10,18,20,6);break;
    case "multiSelect":
     path.moveTo(3,8);path.lineTo(3,5);path.quadTo(3,3,5,3);path.lineTo(8,3);
     path.moveTo(16,3);path.lineTo(19,3);path.quadTo(21,3,21,5);path.lineTo(21,8);
     path.moveTo(21,16);path.lineTo(21,19);path.quadTo(21,21,19,21);path.lineTo(16,21);
     path.moveTo(8,21);path.lineTo(5,21);path.quadTo(3,21,3,19);path.lineTo(3,16);
     line(7,12,10.5f,15.5f,17,9);break;
    case "albumAdd":
     path.moveTo(3,6);path.quadTo(3,4,5,4);path.lineTo(9,4);path.lineTo(11,7);path.lineTo(19,7);
     path.quadTo(21,7,21,9);path.lineTo(21,18);path.quadTo(21,20,19,20);path.lineTo(5,20);
     path.quadTo(3,20,3,18);path.close();line(12,10.5f,12,16.5f);line(9,13.5f,15,13.5f);break;
    case "compose":
     line(3,21,4,16,17,3);path.quadTo(18,2,19,3);path.lineTo(21,5);path.quadTo(22,6,21,7);
     path.lineTo(8,20);path.close();line(15,5,19,9);line(14,21,21,21);break;
    case "search":circle(10,10,7);line(15,15,21,21);break;
    case "screen":rect(2,4,22,17);line(12,17,12,21);line(8,21,16,21);break;
    case "wifi":for(int r=13;r>3;r-=4)path.addArc(12-r,19-r,12+r,19+r,224,92);circle(12,19,.6f);break;
    case "pages":for(int x=3;x<=14;x+=11)for(int y=3;y<=14;y+=11)rect(x,y,x+7,y+7);break;
    case "keep":line(5,21,5,4,19,4,19,21,12,16,5,21);break;
    case "lock":rect(4,10,20,21);path.addArc(8,2,16,10,180,180);line(8,6,8,10);line(16,6,16,10);line(12,14,12,17);break;
    case "space":line(3,15,15,3,22,10,11,21,9,21,3,15);line(9,9,16,16);line(11,21,21,21);break;
    case "import":line(12,3,12,15);line(7,10,12,15,17,10);line(3,16,3,21,21,21,21,16);break;
    case "help":circle(12,12,9);path.addArc(9,6,15,12,180,255);line(12,12,12,13);circle(12,17,.35f);break;
    case "stop":circle(12,12,9);rect(9,9,15,15);break;
    case "grid":rect(3,3,21,21);line(3,11,21,11);line(12,11,12,21);break;
    case "sort":line(5,8,9,4,13,8);line(9,4,9,20);line(12,16,16,20,20,16);line(16,4,16,20);break;
   }
   setBounds(0,0,size,size);
  }
  void line(float... a){path.moveTo(a[0],a[1]);for(int j=2;j<a.length;j+=2)path.lineTo(a[j],a[j+1]);}
  void rect(float a,float b,float c,float d){path.addRoundRect(a,b,c,d,2,2,Path.Direction.CW);}
  void circle(float x,float y,float r){path.addCircle(x,y,r,Path.Direction.CW);}
  public int getIntrinsicWidth(){return size;}
  public int getIntrinsicHeight(){return size;}
  public void draw(Canvas c){Rect b=getBounds();int save=c.save();c.translate(b.left,b.top);c.scale(b.width()/24f,b.height()/24f);c.drawPath(path,p);c.restoreToCount(save);}
  public void setAlpha(int a){p.setAlpha(a);invalidateSelf();}
  public void setColorFilter(ColorFilter f){p.setColorFilter(f);invalidateSelf();}
  public int getOpacity(){return PixelFormat.TRANSLUCENT;}
 }
 static View icon(Main m,String key,int size,int color){
  ImageView v=new ImageView(m);v.setImageDrawable(new Symbol(m,key,size,color));
  v.setImportantForAccessibility(View.IMPORTANT_FOR_ACCESSIBILITY_NO);return v;
 }
 static void end(Main m,TextView v,String key){
  v.setCompoundDrawablesRelative(null,null,new Symbol(m,key,18,v.getCurrentTextColor()),null);
  v.setCompoundDrawablePadding(m.dp(8));
 }
 static void symbol(Main m,TextView v,String key){symbol(m,v,key,m.fg);}
 static void symbol(Main m,TextView v,String key,int color){
  v.setBackground(m.touchSurface(Color.TRANSPARENT,24));
  v.setText("");m.pad(v,0,0);v.setMinWidth(m.dp(40));
  v.setCompoundDrawablesRelative(new Symbol(m,key,22,color),null,null,null);
  v.addOnLayoutChangeListener((view,l,t,r,b,ol,ot,or,ob)->{
   int gap=Math.max(0,(r-l-m.dp(22))/2);
   if(v.getPaddingLeft()!=gap)v.setPadding(gap,0,gap,0);
  });
 }
 static LinearLayout row(Main m,LinearLayout box,String icon,String title,String detail,Runnable fn){
  LinearLayout line=m.row(false);line.setMinimumHeight(m.dp(detail==null?52:68));
  line.setPadding(m.dp(16),m.dp(10),m.dp(14),m.dp(10));
  line.addView(icon(m,icon,21,m.green),m.dp(22),m.dp(22));
  LinearLayout words=m.row(true);words.setPadding(m.dp(13),0,m.dp(10),0);
  words.addView(m.text(title,detail==null?16:17,m.fg,detail!=null));
  if(detail!=null){
   TextView sub=m.text(detail,13,m.muted,false);sub.setPadding(0,m.dp(3),0,0);words.addView(sub);
  }
  m.add(line,words,0,-2,1,0);
  line.addView(icon(m,"next",16,m.muted),m.dp(16),m.dp(16));
  line.setBackground(m.touchSurface(Color.TRANSPARENT,16));
  line.setOnClickListener(v->fn.run());box.addView(line,-1,-2);return line;
 }
}
