package org.shiguang.album;

import android.graphics.drawable.GradientDrawable;
import android.os.Build;
import android.view.*;
import android.widget.*;

/** A foreground modal for frequent, short forms. Uses the existing activity
 * surface, leaving the platform window controller for system dialogs. */
final class PromptCard extends FrameLayout {
 final Main m;
 final LinearLayout card;
 private final View heading;
 private final LinearLayout content;
 final ScrollView scroll;
 final Button positive,negative,neutral;
 private int accessibility,focusMode;
 private View previousFocus;
 View reveal;
 private boolean showing;
 private final View scrim;

 PromptCard(Main m,String title,LinearLayout body,String other,Runnable extra,
            String close,String submit,Runnable action){
  this(m,title,Prompt.header(m,title,false),body,other,extra,close,submit,action);
 }
 PromptCard(Main m,String title,View header,LinearLayout body,String other,Runnable extra,
            String close,String submit,Runnable action){
  super(m);
  this.m=m;heading=header;content=body;
  scrim=new View(m);
  scrim.setBackgroundColor(m.night?0x85000000:0x57000000);
  addView(scrim,-1,-1);
  setOnClickListener(v->close());
  setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_NO);
  setFocusableInTouchMode(true);
  setMotionEventSplittingEnabled(false);
  int gap=m.dp(16);

  card=m.row(true);
  card.setClickable(true);
  if(Build.VERSION.SDK_INT>=28)card.setAccessibilityPaneTitle(title);
  GradientDrawable background=Ui.panel(m,24);
  card.setBackground(background);
  card.setElevation(m.dp(6));
  LayoutParams frame=new LayoutParams(-1,-2,Gravity.CENTER);
  frame.setMargins(gap,gap,gap,gap);
  addView(card,frame);
  card.addView(header,-1,-2);
  scroll=new ScrollView(m);
  scroll.addView(body);
  Prompt.styleContent(m,scroll);
  m.add(card,scroll,-1,-2,1,0);
  LinearLayout footer=m.row(false);
  m.pad(footer,9,5);
  neutral=other==null?null:button(other,false,extra);
  negative=button(close,false,this::close);
  positive=submit==null?null:button(submit,true,action);
  if(neutral!=null)m.add(footer,neutral,0,-2,positive==null?7:4,0);
  footer.addView(new android.widget.Space(m),new LinearLayout.LayoutParams(0,1,neutral==null?4:1));
  m.add(footer,negative,0,-2,3,0);
  if(positive!=null)m.add(footer,positive,0,-2,neutral==null?3:4,0);
  card.addView(footer,-1,-2);
 }
 private Button button(String label,boolean primary,Runnable click){
  Button b=new Button(m,null,0);
  b.setText(label);b.setClickable(true);b.setFocusable(true);
  Prompt.styleButton(m,b,primary,false);
  m.pad(b,4,7);
  b.setOnClickListener(v->{if(showing&&click!=null)click.run();});
  return b;
 }
 @Override protected void onMeasure(int w,int h){
  LayoutParams p=(LayoutParams)card.getLayoutParams();
  p.width=Math.min(m.dp(480),Math.max(0,MeasureSpec.getSize(w)-p.leftMargin-p.rightMargin));
  // Keep actions reachable even with the keyboard open. A tall layout picker
  // scrolls its options and header together on short screens.
  boolean tight=MeasureSpec.getSize(h)<m.dp(460);
  boolean inside=heading.getParent()==content;
  if(tight&&!inside){
   card.removeView(heading);content.addView(heading,0,new LinearLayout.LayoutParams(-1,-2));
  }else if(!tight&&inside){
   content.removeView(heading);card.addView(heading,0,new LinearLayout.LayoutParams(-1,-2));
  }
  p.topMargin=p.bottomMargin=m.dp(tight?6:16);
  super.onMeasure(w,h);
 }
 void show(){
  if(showing||m.isFinishing()||m.isDestroyed())return;
  if(m.closingCard!=null)m.closingCard.remove();
  if(m.activeCard!=null)m.activeCard.dismiss();
  ViewGroup host=(ViewGroup)m.root.getParent();
  if(host==null)return;
  previousFocus=m.root.findFocus();
  accessibility=m.root.getImportantForAccessibility();
  focusMode=m.root.getDescendantFocusability();
  m.root.setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS);
  m.root.setDescendantFocusability(FOCUS_BLOCK_DESCENDANTS);
  showing=true;m.activeCard=this;
  host.addView(this,-1,-1);
  requestFocus();
  scroll.scrollTo(0,0);
  if(reveal!=null)post(()->{
   if(showing&&heading.getParent()==card)reveal.requestRectangleOnScreen(new android.graphics.Rect(0,0,reveal.getWidth(),reveal.getHeight()),true);
  });
  if(Motion.enabled()){
   scrim.setAlpha(0);
   scrim.animate().alpha(1).setDuration(Motion.FAST).setInterpolator(Motion.OUT).start();
   card.setAlpha(.78f);card.setTranslationY(m.dp(10));
   card.animate().alpha(1).translationY(0).setDuration(Motion.BASE).setInterpolator(Motion.OUT).start();
  }
 }
 void dismiss(){finish(false);}
 void close(){finish(Motion.enabled());}
 private void finish(boolean animate){
  if(!showing)return;
  showing=false;m.activeCard=null;
  if(findFocus() instanceof EditText)
   m.getSystemService(android.view.inputmethod.InputMethodManager.class).hideSoftInputFromWindow(getWindowToken(),0);
  card.animate().cancel();scrim.animate().cancel();
  if(animate){
   m.closingCard=this;
   setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS);
   setDescendantFocusability(FOCUS_BLOCK_DESCENDANTS);
   scrim.animate().alpha(0).setDuration(Motion.FAST).start();
   card.animate().translationY(m.dp(8)).alpha(0).setDuration(Motion.FAST).withEndAction(()->{if(m.closingCard==this&&!showing)remove();}).start();
  }else remove();
  m.root.setImportantForAccessibility(accessibility);
  m.root.setDescendantFocusability(focusMode);
  if(previousFocus!=null&&previousFocus.isShown())previousFocus.requestFocus();
  previousFocus=null;
 }
 void remove(){
  if(m.closingCard==this)m.closingCard=null;
  scrim.animate().cancel();card.animate().cancel();
  scrim.setAlpha(1);card.setAlpha(1);card.setTranslationY(0);
  if(getParent() instanceof ViewGroup)((ViewGroup)getParent()).removeView(this);
  setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_NO);
  setDescendantFocusability(FOCUS_BEFORE_DESCENDANTS);
 }
 @Override public boolean dispatchTouchEvent(MotionEvent e){
  return !showing||super.dispatchTouchEvent(e);
 }
 @Override public boolean dispatchKeyEvent(KeyEvent e){
  if(e.getKeyCode()==KeyEvent.KEYCODE_ESCAPE){
   if(e.getAction()==KeyEvent.ACTION_UP)close();
   return true;
  }
  return super.dispatchKeyEvent(e);
 }
 @Override public boolean onGenericMotionEvent(MotionEvent e){return true;}
}
