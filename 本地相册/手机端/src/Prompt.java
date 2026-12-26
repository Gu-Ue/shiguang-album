package org.shiguang.album;

import android.app.AlertDialog;
import android.content.res.ColorStateList;
import android.graphics.Typeface;
import android.graphics.drawable.*;
import android.view.*;
import android.widget.*;

/** Use Android's dialog controller for every listener, list, focus and back action.
 * Bind the current window palette before show(), without caching an Activity. */
final class Prompt extends AlertDialog.Builder {
 private final Main m;
 private final boolean danger;
 Prompt(Main owner){this(owner,false);}
 Prompt(Main owner,boolean destructive){
  super(owner);
  m=owner;danger=destructive;
 }
 // Related settings share one inset surface. The dialog footer stays outside the scroll view.
 static LinearLayout group(Main m,LinearLayout parent){
  LinearLayout box=m.row(true);
  box.setBackground(m.fill(m.bg,16));m.pad(box,12,6);
  LinearLayout.LayoutParams lp=new LinearLayout.LayoutParams(-1,-2);
  lp.topMargin=m.dp(10);parent.addView(box,lp);return box;
 }
 static TextView line(Main m,LinearLayout parent,String value,int color,boolean strong){
  TextView text=m.text(value,strong?15:14,color,strong);
  text.setLineSpacing(m.dp(3),1);m.pad(text,2,5);parent.addView(text,-1,-2);
  return text;
 }
 static void divider(Main m,LinearLayout parent){
  View rule=new View(m);rule.setBackgroundColor(m.line);
  parent.addView(rule,-1,Math.max(1,m.dp(1)));
 }
 private ColorStateList tint(int on,int off){
  return new ColorStateList(new int[][]{{-android.R.attr.state_enabled},{android.R.attr.state_checked},{}},
      new int[]{m.muted&0x66ffffff,on,off});
 }
 private int accent(){return danger?m.warningColor:m.green;}
 @Override public Prompt setTitle(CharSequence label){
  super.setTitle(label);
  LinearLayout header=m.row(false);header.setGravity(Gravity.CENTER_VERTICAL);
  header.setPadding(m.dp(20),m.dp(19),m.dp(18),m.dp(11));
  View mark=new View(m);
  GradientDrawable stripe=m.fill(accent(),4);
  if(m.aurora&&!danger){
   stripe.setOrientation(GradientDrawable.Orientation.TOP_BOTTOM);
   stripe.setColors(m.night?new int[]{0xff7de3ff,m.green,0xffcf92ff}:new int[]{0xff126ab6,m.green,0xff8739cb});
  }
  mark.setBackground(stripe);header.addView(mark,m.dp(4),m.dp(20));
  TextView title=m.text(label.toString(),19,danger?m.warningColor:m.fg,true);
  title.setPadding(m.dp(10),0,0,0);
  if(android.os.Build.VERSION.SDK_INT>=28)title.setAccessibilityHeading(true);
  m.add(header,title,0,-2,1,0);super.setCustomTitle(header);return this;
 }
 @Override public Prompt setView(View view){
  if(view instanceof EditText){
   LinearLayout field=m.row(true);m.pad(field,20,6);field.addView(view,-1,-2);view=field;
  }
  if(view instanceof LinearLayout){
   ScrollView sc=new ScrollView(m);sc.addView(view);view=sc;
  }
  styleContent(view);
  super.setView(view);return this;
 }
 private void styleContent(View v){
  if(v instanceof ScrollView){
   ScrollView s=(ScrollView)v;
   s.setVerticalFadingEdgeEnabled(true);s.setFadingEdgeLength(m.dp(10));
   s.setScrollBarStyle(View.SCROLLBARS_INSIDE_OVERLAY);
   if(android.os.Build.VERSION.SDK_INT>=29)s.setVerticalScrollbarThumbDrawable(m.fill(m.muted,3));
  }
  if(v instanceof CheckBox){
   CheckBox box=(CheckBox)v;
   box.setButtonTintList(tint(m.green,m.muted));
   box.setTextColor(m.fg);box.setMinHeight(m.dp(46));box.setTextSize(15);
   box.setPaddingRelative(m.dp(5),m.dp(6),m.dp(4),m.dp(6));
  }
  if(v instanceof ViewGroup){
   ViewGroup group=(ViewGroup)v;
   for(int j=0;j<group.getChildCount();j++)styleContent(group.getChildAt(j));
  }
 }
 private void styleButton(Button b,boolean primary){
  if(b==null||b.getVisibility()==View.GONE)return;
  b.setAllCaps(false);b.setTextSize(14);b.setTypeface(Typeface.DEFAULT_BOLD);
  b.setSingleLine(false);b.setMaxLines(2);b.setGravity(Gravity.CENTER);
  b.setMinWidth(0);b.setMinimumWidth(0);b.setMinimumHeight(m.dp(48));
  int color=primary?accent():m.pale,ink=primary?(danger?(m.night?0xff38100b:m.white):m.accentInk):m.green;
  b.setTextColor(new ColorStateList(new int[][]{{-android.R.attr.state_enabled},{}},new int[]{m.muted,ink}));
  StateListDrawable fill=new StateListDrawable();
  fill.addState(new int[]{-android.R.attr.state_enabled},m.fill(m.placeholder,16));
  fill.addState(new int[]{},m.fill(color,16));
  b.setBackgroundTintList(null);
  b.setBackground(new InsetDrawable(new RippleDrawable(ColorStateList.valueOf((ink&0xffffff)|0x26000000),
    fill,m.fill(m.white,16)),m.dp(3),m.dp(3),m.dp(3),m.dp(3)));
  b.setPadding(m.dp(13),m.dp(8),m.dp(13),m.dp(8));
 }
 @Override public AlertDialog create(){
  AlertDialog d=super.create();
  Window window=d.getWindow();
  GradientDrawable card=m.fill(m.surface,24);card.setStroke(Math.max(1,m.dp(1)),m.line);
  window.setBackgroundDrawable(new InsetDrawable(card,m.dp(10)));
  window.setDimAmount(m.night?.52f:.34f);
  d.create();
  TextView body=d.findViewById(android.R.id.message);
  if(body!=null){body.setTextColor(m.fg);body.setTextSize(15);body.setLineSpacing(m.dp(3),1);body.setLinkTextColor(m.green);}
  styleButton(d.getButton(-3),false);styleButton(d.getButton(-2),false);styleButton(d.getButton(-1),true);
  ListView list=d.getListView();
  if(list!=null){
   list.setPadding(list.getPaddingLeft(),m.dp(5),list.getPaddingRight(),m.dp(9));
   list.setDivider(new ColorDrawable(m.line));list.setDividerHeight(Math.max(1,m.dp(1)));
   list.setVerticalFadingEdgeEnabled(true);list.setFadingEdgeLength(m.dp(9));
   list.setSelector(new RippleDrawable(ColorStateList.valueOf((m.green&0xffffff)|0x24000000),null,m.fill(m.white,12)));
   if(android.os.Build.VERSION.SDK_INT>=29)list.setVerticalScrollbarThumbDrawable(m.fill(m.muted,3));
   list.setOnHierarchyChangeListener(new ViewGroup.OnHierarchyChangeListener(){
    public void onChildViewRemoved(View parent,View row){}
    public void onChildViewAdded(View parent,View row){
     if(!(row instanceof TextView))return;
     TextView text=(TextView)row;
     text.setSingleLine(false);text.setEllipsize(null);text.setMinHeight(m.dp(48));
     text.getLayoutParams().height=ViewGroup.LayoutParams.WRAP_CONTENT;
     text.setPaddingRelative(m.dp(20),m.dp(10),m.dp(20),m.dp(10));
     text.setTextSize(15);text.setTextColor(tint(m.green,m.fg));
     text.setCompoundDrawableTintList(tint(m.green,m.muted));
     if(row instanceof CheckedTextView)((CheckedTextView)row).setCheckMarkTintList(tint(m.green,m.muted));
    }
   });
  }
  return d;
 }
}
