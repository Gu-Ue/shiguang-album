package org.shiguang.album;

import android.app.AlertDialog;
import android.content.res.ColorStateList;
import android.graphics.Typeface;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.Path;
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
 // Keep CheckBox semantics, touch feedback and state saving. The palette is
 // already known, so avoid inflating a framework animated selector per option.
 static CheckBox check(Main m){
  CheckBox box=new CheckBox(m,null,0);
  box.setClickable(true);box.setFocusable(true);box.setGravity(Gravity.CENTER_VERTICAL);
  box.setButtonDrawable(new Drawable(){
   final Paint pen=new Paint(Paint.ANTI_ALIAS_FLAG);
   final Path tick=new Path();
   {tick.moveTo(10,16);tick.lineTo(14,20);tick.lineTo(22,12);
    pen.setStrokeCap(Paint.Cap.ROUND);pen.setStrokeJoin(Paint.Join.ROUND);pen.setStrokeWidth(2);}
   @Override public int getIntrinsicWidth(){return m.dp(32);}
   @Override public int getIntrinsicHeight(){return m.dp(32);}
   @Override public boolean isStateful(){return true;}
   @Override protected boolean onStateChange(int[] state){invalidateSelf();return true;}
   @Override public void draw(Canvas c){
    android.graphics.Rect b=getBounds();c.save();c.translate(b.left,b.top);c.scale(b.width()/32f,b.height()/32f);
    boolean on=box.isChecked();
    pen.setColor(on?m.green:m.muted);pen.setAlpha(box.isEnabled()?255:102);
    pen.setStyle(on?Paint.Style.FILL:Paint.Style.STROKE);
    if(on){
     c.drawRoundRect(7,7,25,25,2,2,pen);pen.setStyle(Paint.Style.STROKE);
     pen.setColor(m.accentInk);c.drawPath(tick,pen);
    }else c.drawRoundRect(8,8,24,24,1,1,pen);
    c.restore();
   }
   @Override public void setAlpha(int a){}
   @Override public void setColorFilter(android.graphics.ColorFilter f){}
   @Override public int getOpacity(){return android.graphics.PixelFormat.TRANSLUCENT;}
  });
  box.setBackground(new RippleDrawable(ColorStateList.valueOf((m.green&0xffffff)|0x24000000),null,m.fill(m.white,12)));
  return box;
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
 private static ColorStateList tint(Main m,int on,int off){
  return new ColorStateList(new int[][]{{-android.R.attr.state_enabled},{android.R.attr.state_checked},{}},
      new int[]{m.muted&0x66ffffff,on,off});
 }
 // Draw once with the dialog. No icon font or animation is needed.
 static View badge(Main m,String label,boolean danger){
  final int ink=danger?m.warningColor:m.green;
  final Paint pen=new Paint(Paint.ANTI_ALIAS_FLAG);
  pen.setColor(ink);pen.setStyle(Paint.Style.STROKE);pen.setStrokeWidth(1.8f);
  pen.setStrokeCap(Paint.Cap.ROUND);pen.setStrokeJoin(Paint.Join.ROUND);
  final Path path=new Path();
  if(danger){
   path.moveTo(12,3);path.lineTo(22,20);path.lineTo(2,20);path.close();
   path.moveTo(12,9);path.lineTo(12,13);path.moveTo(12,16);path.lineTo(12,16.1f);
  }else if(label.contains("无线")||label.contains("连接")){
   for(int r:new int[]{16,11,6})path.addArc(12-r,19-r,12+r,19+r,228,84);
   path.addCircle(12,19,0.8f,Path.Direction.CW);
  }else if(label.contains("搜索")){
   path.addCircle(10,10,7,Path.Direction.CW);path.moveTo(15,15);path.lineTo(21,21);
  }else if(label.contains("相册")){
   path.addRoundRect(3,6,21,20,3,3,Path.Direction.CW);path.moveTo(7,3);path.lineTo(17,3);
   path.moveTo(8,13);path.lineTo(16,13);path.moveTo(12,9);path.lineTo(12,17);
  }else if(label.contains("保留")||label.contains("排除")||label.contains("标记")){
   path.moveTo(5,21);path.lineTo(5,4);path.lineTo(19,4);path.lineTo(19,21);
   path.lineTo(12,16);path.close();
  }else if(label.contains("空间")||label.contains("核对")){
   path.addCircle(12,12,9,Path.Direction.CW);path.moveTo(8,12);path.lineTo(11,15);path.lineTo(16,9);
  }else{
   for(int x:new int[]{3,14})for(int y:new int[]{3,14})path.addRoundRect(x,y,x+7,y+7,1.6f,1.6f,Path.Direction.CW);
  }
  View view=new View(m){
   @Override protected void onDraw(Canvas canvas){
    float scale=getWidth()/38f;canvas.save();canvas.scale(scale,scale);canvas.translate(7,7);
    canvas.drawPath(path,pen);canvas.restore();
   }
  };
  GradientDrawable tile=m.fill((ink&0xffffff)|0x1d000000,13);
  if(m.aurora&&!danger){
   tile.setOrientation(GradientDrawable.Orientation.TL_BR);
   tile.setColors(new int[]{0x2e20b6fa,0x26a660fa});
  }
  view.setBackground(tile);view.setImportantForAccessibility(View.IMPORTANT_FOR_ACCESSIBILITY_NO);
  return view;
 }

 @Override public Prompt setTitle(CharSequence label){
  super.setTitle(label);
  super.setCustomTitle(header(m,label,danger));return this;
 }
 static LinearLayout header(Main m,CharSequence label,boolean danger){
  LinearLayout header=m.row(false);header.setGravity(Gravity.CENTER_VERTICAL);
  header.setPadding(m.dp(20),m.dp(16),m.dp(18),m.dp(9));
  header.addView(badge(m,label.toString(),danger),m.dp(36),m.dp(36));
  TextView title=m.text(label.toString(),19,danger?m.warningColor:m.fg,true);
  title.setPadding(m.dp(10),0,0,0);
  if(android.os.Build.VERSION.SDK_INT>=28)title.setAccessibilityHeading(true);
  m.add(header,title,0,-2,1,0);return header;
 }
 @Override public Prompt setView(View view){
  if(view instanceof EditText){
   LinearLayout field=m.row(true);m.pad(field,20,6);field.addView(view,-1,-2);view=field;
  }
  if(view instanceof LinearLayout){
   ScrollView sc=new ScrollView(m);sc.addView(view);view=sc;
  }
  styleContent(m,view);
  super.setView(view);return this;
 }
 static void styleContent(Main m,View v){
  if(v instanceof ScrollView){
   ScrollView s=(ScrollView)v;
   s.setVerticalFadingEdgeEnabled(true);s.setFadingEdgeLength(m.dp(10));
   s.setScrollBarStyle(View.SCROLLBARS_INSIDE_OVERLAY);
   if(android.os.Build.VERSION.SDK_INT>=29)s.setVerticalScrollbarThumbDrawable(m.fill(m.muted,3));
  }
  if(v instanceof CheckBox){
   CheckBox box=(CheckBox)v;
   box.setButtonTintList(tint(m,m.green,m.muted));
   box.setTextColor(m.fg);box.setMinHeight(m.dp(46));box.setTextSize(15);
   box.setPaddingRelative(m.dp(5),m.dp(6),m.dp(4),m.dp(6));
  }
  if(v instanceof ViewGroup){
   ViewGroup group=(ViewGroup)v;
   for(int j=0;j<group.getChildCount();j++)styleContent(m,group.getChildAt(j));
  }
 }
 static void styleButton(Main m,Button b,boolean primary,boolean danger){
  if(b==null||b.getVisibility()==View.GONE)return;
  b.setAllCaps(false);b.setTextSize(14);b.setTypeface(Typeface.DEFAULT_BOLD);
  b.setSingleLine(false);b.setMaxLines(2);b.setGravity(Gravity.CENTER);
  b.setMinWidth(0);b.setMinimumWidth(0);b.setMinimumHeight(m.dp(48));
  int color=primary?(danger?m.warningColor:m.green):m.pale,ink=primary?(danger?(m.night?0xff38100b:m.white):m.accentInk):m.green;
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
  styleButton(m,d.getButton(-3),false,danger);styleButton(m,d.getButton(-2),false,danger);styleButton(m,d.getButton(-1),true,danger);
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
     text.setTextSize(15);text.setTextColor(tint(m,m.green,m.fg));
     text.setCompoundDrawableTintList(tint(m,m.green,m.muted));
     if(row instanceof CheckedTextView)((CheckedTextView)row).setCheckMarkTintList(tint(m,m.green,m.muted));
    }
   });
  }
  return d;
 }
}
