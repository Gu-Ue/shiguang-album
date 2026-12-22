package org.shiguang.album;
import android.view.*;
import android.graphics.*;
import android.widget.*;
import java.util.*;
final class MonthRail extends View {
 final Main m;final TextView bubble;
 final ArrayList<Integer> offsets=new ArrayList<>();
 final Paint p=new Paint(Paint.ANTI_ALIAS_FLAG);
 int index;boolean sliding;
 MonthRail(Main a,FrameLayout stack){
  super(a);m=a;
  bubble=a.text("",18,a.white,true);bubble.setBackground(a.fill(a.aurora?0xf0433c9d:0xf01b493d,15));a.pad(bubble,16,11);
  FrameLayout.LayoutParams lp=new FrameLayout.LayoutParams(-2,-2,Gravity.RIGHT|Gravity.TOP);
  lp.rightMargin=a.dp(44);stack.addView(bubble,lp);bubble.setVisibility(GONE);
  stack.addView(this,new FrameLayout.LayoutParams(a.dp(35),-1,Gravity.RIGHT));
  setContentDescription("按月份滑动");setFocusable(true);setClickable(true);
 }
 void reset(){
  offsets.clear();String prev="";
  for(int i=0;i<m.shown.size();i++){
   String date=m.shown.get(i).date;
   if(i==0||!date.startsWith(prev)){offsets.add(i);prev=date.substring(0,7);}
  }
  sliding=false;index=0;bubble.setVisibility(GONE);
  setVisibility(m.tab==4||offsets.size()<2?GONE:VISIBLE);invalidate();
 }
 void follow(int first){
  if(sliding||getVisibility()!=VISIBLE)return;
  int at=Collections.binarySearch(offsets,first),next=Math.max(0,at<0?-at-2:at);
  if(index!=next){index=next;invalidate();}
 }
 float height(){return Math.max(1,getHeight()-m.dp(48));}
 float y(int i){return m.dp(24)+height()*i/Math.max(1,offsets.size()-1);}
 protected void onDraw(Canvas c){
  if(offsets.size()<2)return;
  float x=getWidth()-m.dp(13);
  p.setStrokeCap(Paint.Cap.ROUND);p.setColor(m.night?(m.aurora?0x85161932:0x85131f19):0xb0ffffff);p.setStrokeWidth(m.dp(4));c.drawLine(x,y(0),x,y(offsets.size()-1),p);
  p.setColor(m.aurora?(m.night?0xadbcc3ef:0xa44e5591):(m.night?0xadb2c9be:0xa439594a));p.setStrokeWidth(m.dp(2));c.drawLine(x,y(0),x,y(offsets.size()-1),p);
  float last=-99;String year="";
  for(int i=0;i<offsets.size();i++){
   String s=m.shown.get(offsets.get(i)).date.substring(0,4);
   if(!s.equals(year)&&y(i)-last>m.dp(14)){year=s;last=y(i);c.drawCircle(x,last,m.dp(3),p);}
  }
  float cy=y(index);p.setColor(m.green);c.drawRoundRect(x-m.dp(9),cy-m.dp(19),x+m.dp(9),cy+m.dp(19),m.dp(9),m.dp(9),p);
  p.setColor(m.accentInk);for(int t=-1;t<=1;t++)c.drawLine(x-m.dp(4),cy+t*m.dp(4),x+m.dp(4),cy+t*m.dp(4),p);
 }
 public boolean onTouchEvent(MotionEvent e){
  if(offsets.size()<2)return false;
  int type=e.getActionMasked();
  if(type==0&&GridScale.compact(m.cols)&&e.getX()<getWidth()-m.dp(20))return false;
  if(type==0){sliding=true;getParent().requestDisallowInterceptTouchEvent(true);}
  if(type==0||type==2||type==1){
   int next=Math.max(0,Math.min(offsets.size()-1,Math.round((e.getY()-m.dp(24))*(offsets.size()-1)/height())));
   if(type==MotionEvent.ACTION_MOVE&&index==next)return true;
   index=next;
   int pos=offsets.get(index);
   String d=m.shown.get(pos).date;
   bubble.setText(d.substring(0,4)+" 年 "+d.substring(5,7)+" 月");
   bubble.setVisibility(VISIBLE);bubble.setTranslationY(Math.max(0,Math.min(getHeight()-m.dp(56),y(index)-m.dp(25))));
   int row=m.adapter.rowAt(pos);
   m.grid.setSelectionFromTop(row,m.adapter.rows.get(row).heading?0:m.dp(48));
   if(type==MotionEvent.ACTION_UP)((Main.PinchGrid)m.grid).hint(pos);
   invalidate();
  }
  if(type==1||type==3){sliding=false;bubble.setVisibility(GONE);getParent().requestDisallowInterceptTouchEvent(false);}
  return true;
 }
}
