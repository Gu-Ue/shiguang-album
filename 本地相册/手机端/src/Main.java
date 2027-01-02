package org.shiguang.album;
import android.app.*;
import org.json.*;
import android.content.*;
import android.content.res.Configuration;
import android.os.*;
import android.graphics.*;
import android.graphics.drawable.*;
import android.media.*;
import android.text.*;
import android.util.*;
import android.view.*;
import android.widget.*;
import android.net.Uri;
import java.util.*;
import java.io.*;
import java.util.concurrent.*;
import java.util.concurrent.atomic.*;
import java.net.*;

public class Main extends Activity {
 final int white=Color.WHITE;
 int bg,fg,green,muted,pale,surface,line,accentInk,placeholder,warningColor;
 boolean night,galleryNight;
 Appearance appearance=Appearance.SYSTEM;
 static final String LOOK="appearance";
 // Keep the activity's base configuration tied to Android. Only this window's
 // widgets and dialogs see the manual light/dark override.
 private android.content.res.Resources skinResources;
 private android.content.res.Resources.Theme skinTheme;
 @Override protected void attachBaseContext(Context base){
  appearance=Appearance.read(base.getSharedPreferences(LOOK,MODE_PRIVATE).getString("mode",null));
  super.attachBaseContext(base);
 }
 @Override public android.content.res.Resources getResources(){
  return skinResources==null?super.getResources():skinResources;
 }
 @Override public android.content.res.Resources.Theme getTheme(){
  return skinTheme==null?super.getTheme():skinTheme;
 }
 boolean darkNow(){
  return appearance.dark((super.getResources().getConfiguration().uiMode&Configuration.UI_MODE_NIGHT_MASK)==Configuration.UI_MODE_NIGHT_YES);
 }
 Wireless.Panel backupPanel;
 PromptCard activeCard,closingCard;
 private PromptCard gridChoices;
 private int gridChoiceKey;
 void releaseCards(){
  if(activeCard!=null)activeCard.dismiss();
  if(closingCard!=null)closingCard.remove();
  gridChoices=null;backupPanel=null;
 }
 void applySkin(){
  releaseCards();
  palette();galleryNight=night;
  skinResources=null;
  if(appearance!=Appearance.SYSTEM){
   Configuration override=new Configuration();
   override.uiMode=night?Configuration.UI_MODE_NIGHT_YES:Configuration.UI_MODE_NIGHT_NO;
   skinResources=getBaseContext().createConfigurationContext(override).getResources();
  }
  skinTheme=getResources().newTheme();
  skinTheme.applyStyle(albumTheme(),true);
 }
 boolean aurora,frost;
 Bitmap frostMap;
 boolean frostNight;
 void pageSurface(View v){
  if(!frost){v.setBackgroundColor(bg);return;}
  if(frostMap==null||frostNight!=night){
   frostMap=Frost.artwork(night);
   frostNight=night;
  }
  android.graphics.drawable.BitmapDrawable backdrop=new android.graphics.drawable.BitmapDrawable(getResources(),frostMap);
  backdrop.setFilterBitmap(true);backdrop.setGravity(Gravity.FILL);
  v.setBackground(backdrop);
 }
 Aurora light;
 Bitmap ribbon;
 // Use the same colorAccent in framework controls, dialogs and our custom views.
 int albumTheme(){
  int id=(frost||aurora)?getResources().getIdentifier(frost?"AlbumFrost":"AlbumAurora","style",getPackageName()):0;
  return id==0?getApplicationInfo().theme:id;
 }
 void palette(){
  frost=getSharedPreferences(LOOK,MODE_PRIVATE).getBoolean("frost",false);
  aurora=!frost&&getSharedPreferences(LOOK,MODE_PRIVATE).getBoolean("aurora",true);
  night=darkNow();
  bg=night?0xff121619:0xfff8f9f8;
  fg=night?0xfff0f3f5:0xff212c31;
  green=night?0xff8adbd0:0xff216b65;
  accentInk=night?0xff092e24:white;
  muted=night?0xffb4c0c4:0xff58696d;
  pale=night?0xff233e3e:0xffe3efeb;
  surface=night?0xff1e2529:white;
  line=night?0xff3c5047:0xffd6dfd8;
  placeholder=night?0xff293235:0xffe8eeed;
  warningColor=night?0xffffa398:0xffa33329;
  if(frost){
   bg=night?0xff212125:0xfff2f1ef;fg=night?0xfff8f7f5:0xff272729;
   green=night?0xffffffff:0xff151619;accentInk=night?0xff222226:white;
   muted=night?0xffd3d2d4:0xff4f4e51;pale=night?0xff454448:0xffe5e4e2;
   surface=night?0xff29282c:0xfffbfaf8;line=night?0xff646366:0xffc7c6c4;
   placeholder=night?0xff39383c:0xffe4e3e1;
   warningColor=night?0xffffb4af:0xff962c2a;
  }else if(aurora){
   bg=night?0xff0c0f1f:0xfff8f9ff;fg=night?0xfff5f6ff:0xff182041;
   green=night?0xffaebfff:0xff4949b6;accentInk=night?0xff15162e:white;
   muted=night?0xffb8bfdc:0xff515b7d;pale=night?0xff2c3158:0xffe6e9ff;
   surface=night?0xff161b34:0xffffffff;line=night?0xff323959:0xffe0e3fa;
   placeholder=night?0xff242a49:0xffe9edfa;
  }
 }
 Dialog sectionDialog;
 int sectionKind;
 Dialog sectionDialog(int kind){
  Dialog panel=new Dialog(this,albumTheme());
  sectionDialog=panel;sectionKind=kind;
  panel.setOnDismissListener(ignored->{if(sectionDialog==panel){sectionDialog=null;sectionKind=0;}});
  return panel;
 }
 static class BrowseState{
  int tab,row,top,section,step=-2,guideOrigin,guideScroll,slot,detail; int[] rows,tops;
  String folder,query,title,open,day;
  GridAnchor anchor,timeline;
  boolean find,selecting;
  Map<String,Integer> result;
  Set<String> selected=new HashSet<>();
 }
 public Object onRetainNonConfigurationInstance(){
  if(grid==null)return null;
  BrowseState v=new BrowseState();
  deck.remember();v.slot=deck.slot;v.detail=deck.detail;v.rows=deck.rows.clone();v.tops=deck.tops.clone();
  v.tab=tab;v.day=dayFilter;v.folder=album;v.query=search.getText().toString();v.title=resultTitle;
  v.result=new HashMap<>(results);v.find=find.getVisibility()==View.VISIBLE;
  v.anchor=deck.mainGrid()?gridAnchor():null;v.timeline=deck.timelineAnchor;
  v.row=grid.getFirstVisiblePosition();v.top=grid.getChildCount()>0?grid.getChildAt(0).getTop()-grid.getPaddingTop():0;
  if(guide!=null){v.find=false;v.step=guide.step;v.guideOrigin=guide.previousScreen;v.guideScroll=guide.previousScroll;}
  if(sectionDialog!=null&&sectionDialog.isShowing())v.section=sectionKind;
  if(sequence!=null&&viewer!=null&&viewer.isShowing())v.open=sequence.get(at).tag;
  v.selecting=guide==null&&selection.active;
  if(v.selecting)for(Vault.Item item:shown)if(selection.has(item.tag))v.selected.add(item.tag);
  return v;
 }
 void resumeBrowse(BrowseState v){
  if(v==null){filter();return;}
  System.arraycopy(v.rows,0,deck.rows,0,Math.min(v.rows.length,deck.rows.length));System.arraycopy(v.tops,0,deck.tops,0,Math.min(v.tops.length,deck.tops.length));
  deck.timelineAnchor=v.timeline;
  album=v.folder;dayFilter=v.day;tab=v.tab;resultTitle=v.title;results.putAll(v.result);
  setQuery(v.query);deck.restore(v.slot,v.detail);
  if(v.find){find.setVisibility(View.VISIBLE);searchStyle(true);}
  if(v.selecting&&!shown.isEmpty()){
   startSelection(-1);for(String key:v.selected)selection.toggle(key);refreshSelection();
  }
  grid.setSelectionFromTop(v.row,v.top);
  restoreAnchor(v.anchor,false);
  if(v.open!=null)for(int i=0;i<shown.size();i++)if(v.open.equals(shown.get(i).tag)){show(i);break;}
  if(v.section==3)connectDialog();
  if(v.step>=-1)root.post(()->{tour();if(guide==null)return;guide.previousScreen=v.guideOrigin;guide.previousScroll=v.guideScroll;guide.page(v.step);});
 }
 final ExecutorService jobs=Executors.newSingleThreadExecutor(),images=Executors.newFixedThreadPool(3),media=Executors.newFixedThreadPool(2);
 final LruCache<String,Bitmap> cache=new LruCache<String,Bitmap>(18000){protected int sizeOf(String key,Bitmap value){return Math.max(1,(value.getAllocationByteCount()+1023)/1024);}};
 Vault vault;
 HomeDeck deck; TextView backHome;
 LinearLayout root,columns,filters;
 ListView grid;
 volatile JSONObject areas=new JSONObject();
 void loadAreas(boolean live)throws Exception{
  File f=new File(getFilesDir(),"place-names.json");
  byte[] data=live?vault.get("places",3000000):Vault.read(new FileInputStream(f),3000000);
  JSONObject names=new JSONObject(new String(data,"UTF-8"));
  if(live)Vault.save(f,data);
  boolean changed=live&&!areas.toString().equals(names.toString());
  areas=names;
  if(live&&changed)ui(()->{
   adapter.rebuild();
   for(int j=0;j<grid.getChildCount();j++){
    int row=grid.getFirstVisiblePosition()+j;
    if(row<adapter.getCount()&&adapter.getItemViewType(row)==0&&grid.getChildAt(j) instanceof LinearLayout){
     LinearLayout line=(LinearLayout)grid.getChildAt(j);
     if(line.getChildAt(1) instanceof TextView){
      String label=adapter.rows.get(row).area;
      ((TextView)line.getChildAt(1)).setText(label);
     }
    }
   }
   if(!q.isEmpty())filter();
  });
 }
 MonthRail months;
 volatile JSONObject docs=new JSONObject();
 boolean maskDocuments=true;
 // Never composite the source under a shield. An antialiased clip or a
 // fractional transform can otherwise reveal its edge, even with opaque paint.
 static class Thumbnail extends ImageView {
  Thumbnail(Context context){super(context);}
  // Fixed-size tiles already have their final bounds. ImageView updates its
  // matrix and invalidates the pixels synchronously when the bitmap changes.
  private boolean replacing;
  final void replaceFixed(Bitmap bitmap){
   ViewGroup.LayoutParams lp=getLayoutParams();
   replacing=isLaidOut()&&!isLayoutRequested()&&!getAdjustViewBounds()&&lp!=null
     &&lp.width!=ViewGroup.LayoutParams.WRAP_CONTENT&&lp.height!=ViewGroup.LayoutParams.WRAP_CONTENT;
   try{setImageBitmap(bitmap);}finally{replacing=false;}
  }
  @Override public void requestLayout(){if(!replacing)super.requestLayout();}
  @Override protected final void onDraw(Canvas c){
   if(!(getForeground() instanceof Main.Shield))drawPhoto(c);
  }
  protected void drawPhoto(Canvas c){super.onDraw(c);}
 }
 final WeakHashMap<ImageView,Vault.Item> guarded=new WeakHashMap<>();
 boolean shielded(Vault.Item x){return maskDocuments&&x!=null&&suspect(x);}
 // Keep the opaque tile and the anti-aliased emblem separate. The path is
 // shared by the regular and compact grids and never scaled from a small bitmap.
 final Paint badgePen=new Paint(Paint.ANTI_ALIAS_FLAG);
 final Path badgeOutline=new Path();
 void portrait(Canvas c,int w,int h){
  float r=Math.min(dp(30),Math.min(w,h)*.167f);
  if(r<=0)return;
  badgePen.setColor(green|0xff000000);badgePen.setStyle(Paint.Style.STROKE);
  badgePen.setStrokeCap(Paint.Cap.ROUND);badgePen.setStrokeJoin(Paint.Join.ROUND);
  badgePen.setStrokeWidth(Math.max(1.5f,r*.125f));
  float x=w*.5f,y=h*.5f;
  badgeOutline.rewind();
  badgeOutline.addRoundRect(x-r,y-r,x+r,y+r,r*.27f,r*.27f,Path.Direction.CW);
  badgeOutline.addCircle(x,y-r*.29f,r*.333f,Path.Direction.CW);
  badgeOutline.moveTo(x-r*.59f,y+r*.60f);
  badgeOutline.cubicTo(x-r*.50f,y+r*.11f,x+r*.50f,y+r*.11f,x+r*.59f,y+r*.60f);
  c.drawPath(badgeOutline,badgePen);
 }
 final class Shield extends Drawable{
  final Paint pen=new Paint(Paint.ANTI_ALIAS_FLAG);
  public void draw(Canvas c){
   Rect b=getBounds();
   pen.setStyle(Paint.Style.FILL);pen.setColor((frost&&night)?0xff39383c:(pale|0xff000000));c.drawRect(b,pen);
   c.save();c.translate(b.left,b.top);portrait(c,b.width(),b.height());c.restore();
  }
  public void setAlpha(int a){}
  public void setColorFilter(ColorFilter f){}
  public int getOpacity(){return PixelFormat.OPAQUE;}
 }
 void guard(ImageView v,Vault.Item x){
  if(x==null)guarded.remove(v);else guarded.put(v,x);
  refreshShield(v,x);
 }
 void refreshShield(ImageView v,Vault.Item x){
  if(shielded(x)){
   if(!(v.getForeground() instanceof Shield))v.setForeground(new Shield());
   else v.invalidate();
   v.setContentDescription("疑似证件，缩略图已遮挡");
  }else if(v.getForeground() instanceof Shield){v.setForeground(null);v.setContentDescription(x==null?null:x.name);}
 }
 void refreshShields(){
  if(months!=null)months.bubble.resetPreview();
  for(Map.Entry<ImageView,Vault.Item> e:guarded.entrySet()){
   ImageView v=e.getKey();if(v!=null)refreshShield(v,e.getValue());
  }
  if(adapter!=null&&grid!=null){if(selection.active)refreshSelection();else adapter.updateVisible();}
  if(photoHeader&&deck!=null)deck.timeline.invalidate();
 }
 void styleSwitch(Switch toggle){
  toggle.setShowText(false);toggle.setSwitchMinWidth(dp(44));toggle.setSwitchPadding(dp(8));
  GradientDrawable track=fill(muted,14);track.setSize(dp(48),dp(26));
  toggle.setTrackDrawable(track);
  toggle.setTrackTintList(new android.content.res.ColorStateList(
   new int[][]{{android.R.attr.state_checked},{}},new int[]{green,(muted&0xffffff)|0x99000000}));
  GradientDrawable knob=fill(white,12);knob.setSize(dp(20),dp(20));
  LayerDrawable thumb=new LayerDrawable(new Drawable[]{knob});
  int inset=dp(3);thumb.setLayerInset(0,inset,inset,inset,inset);
  toggle.setThumbDrawable(thumb);
  toggle.setThumbTintList(new android.content.res.ColorStateList(
   new int[][]{{android.R.attr.state_checked},{}},new int[]{accentInk,white}));
 }
 Switch privacySwitch(){
  Switch b=new Switch(this);styleSwitch(b);b.setText("遮挡疑似证件缩略图");b.setTextColor(fg);b.setTextSize(15);
  b.setMinHeight(dp(48));pad(b,10,6);b.setChecked(maskDocuments);
  b.setTrackTintList(new android.content.res.ColorStateList(new int[][]{{android.R.attr.state_checked},{}},new int[]{green,muted}));
  b.setThumbTintList(android.content.res.ColorStateList.valueOf(white));
  b.setOnCheckedChangeListener((v,on)->{
   maskDocuments=on;vault.pref.edit().putBoolean("maskDocuments",on).apply();
   gridChoices=null;refreshShields();if(deck!=null)deck.invalidatePage(1);
  });
  return b;
 }
 void updateDocs(boolean live)throws Exception{
  File f=new File(getFilesDir(),"docs.json");
  byte[] data=live?vault.get("documents",2000000):Vault.read(new FileInputStream(f),2000000);
  JSONObject j=new JSONObject(new String(data,"UTF-8"));
  if(live)vault.save(f,data);boolean changed=!docs.toString().equals(j.toString());docs=j;if(changed&&live)ui(this::refreshShields);
 }
 boolean suspect(Vault.Item x){return docs.optInt(x.tag,0)==1&&!vault.pref.getBoolean("ordinary."+x.tag,false);}
 boolean kept(Vault.Item x){return vault.pref.getBoolean("keep."+x.tag,false)||suspect(x);}
 static final int HEART=4,FAVORITES=7,SHOTS=8,STILLS=9,ON_DAY=10;
 String dayFilter="";
 boolean favoritesChanged;
 ImageButton heartButton,markSelected;
 boolean favorite(Vault.Item x){return vault.pref.getBoolean("heart."+x.tag,false);}
 boolean protectedFavorite(String tag){return vault.pref.getBoolean("heart.".concat(tag),false);}
 boolean visibleInCollection(Vault.Item x,boolean hide){
  if(tab==FAVORITES)return favorite(x);
  if(tab==SHOTS)return !x.video&&PhotoFilter.screen(x.name,x.album);
  if(tab==STILLS)return !x.video;
  if(tab==ON_DAY)return x.date.startsWith(dayFilter);
  return tab!=0||!hide||x.video||!PhotoFilter.screen(x.name,x.album);
 }
 void markHeart(ImageButton b,boolean saving){
  b.setSelected(saving);
  b.setContentDescription(saving?"取消收藏":"加入个人收藏");
  b.invalidate();
 }
 void selectFavorites(){
  if(!selection.active||selection.count()==0)return;
  boolean save=!markSelected.isSelected();
  SharedPreferences.Editor edit=vault.pref.edit();
  for(Vault.Item x:shown)if(selection.has(x.tag)){
   if(save)edit.putBoolean("heart."+x.tag,true);else edit.remove("heart."+x.tag);
  }
  edit.apply();stopSelection();
  if(tab==FAVORITES)filter();else adapter.updateVisible();
  toast(save?"已加入个人收藏":"已取消收藏");
 }
 Feedback feedback;
 void toggleFavorite(){
  if(sequence==null||stage==null||!stage.idle())return;
  Vault.Item item=sequence.get(at);
  boolean save=!favorite(item);
  SharedPreferences.Editor edit=vault.pref.edit();
  if(save)edit.putBoolean("heart."+item.tag,true);else edit.remove("heart."+item.tag);
  edit.apply();
  favoritesChanged=true;markHeart(heartButton,save);adapter.updateVisible();
  if(Motion.enabled()){
  heartButton.animate().cancel();heartButton.setScaleX(.9f);heartButton.setScaleY(.9f);
  heartButton.animate().scaleX(1).scaleY(1).setDuration(170)
   .setInterpolator(new android.view.animation.OvershootInterpolator(1.5f)).start();
  }
  heartButton.performHapticFeedback(HapticFeedbackConstants.VIRTUAL_KEY);
  heartButton.announceForAccessibility(save?"已收藏":"已取消收藏");
  if(save)Feedback.spark(heartButton);
 }
 void collections(){collections(null);}
 void collections(Guide lesson){
  int total=vault.list.size(),stars=0,videos=0,shots=0;
  for(Vault.Item x:vault.list){
   if(favorite(x))stars++;
   if(x.video)videos++;else if(PhotoFilter.screen(x.name,x.album))shots++;
  }
  Motion.Sheet outside=new Motion.Sheet(this);
  Dialog d=new Dialog(this,albumTheme()){
   @Override public void onBackPressed(){outside.close(this::dismiss);}
  };
  Runnable close=()->outside.close(d::dismiss);
  if(d.getWindow()!=null)d.getWindow().clearFlags(WindowManager.LayoutParams.FLAG_DIM_BEHIND);
  LinearLayout box=row(true);box.setBackground(Ui.panel(this,26));pad(box,16,14);
  LinearLayout title=row(false);pad(title,6,3);
  add(title,text("浏览照片",22,fg,true),0,-2,1,0);
  title.addView(headerIcon("check","完成",close),dp(44),dp(46));box.addView(title);
  int[] kinds={0,FAVORITES,STILLS,2,SHOTS};
  int[] counts={total,stars,total-videos,videos,shots};
  String[] names={"全部项目","个人收藏","仅照片","视频","截屏"};
  for(int i=0;i<kinds.length;i++){
   final int target=kinds[i];
   LinearLayout cell=row(false);pad(cell,12,13);cell.setMinimumHeight(dp(48));
   if(tab==target)cell.setBackground(fill(pale,16));
   TextView label=text(names[i],16,target==FAVORITES?(night?0xffffa8b5:0xffad3153):fg,tab==target);
   add(cell,label,0,-2,1,0);
   cell.addView(text(String.valueOf(counts[i]),15,tab==target?green:muted,false));
   cell.setOnClickListener(v->{close.run();go(target);});add(box,cell,-1,-2,0,2);
  }
  if(tab==0)Ui.row(this,box,"grid","照片布局",cols+" 列",()->{close.run();columnPicker();});
  box.addView(new android.widget.Space(this),-1,dp(12));
  box.addView(privacySwitch());
  Switch hide=new Switch(this);styleSwitch(hide);hide.setText("主图库隐藏截屏");hide.setTextColor(fg);
  hide.setTextSize(15);pad(hide,10,12);hide.setMinHeight(dp(48));
  hide.setChecked(vault.pref.getBoolean("hideShots",false));box.addView(hide);
  hide.setOnCheckedChangeListener((b,enabled)->{
   vault.pref.edit().putBoolean("hideShots",enabled).apply();
   if(tab==0)filter();
  });
  TextView note=text("按文件名和目录识别，仍可在「截屏」中查看。",13,muted,false);
  pad(note,10,4);box.addView(note);
  if(lesson!=null){lesson.scrollPanel(box);return;}
  ScrollView scroller=new ScrollView(this){
   @Override protected void onMeasure(int w,int h){
    super.onMeasure(MeasureSpec.makeMeasureSpec(Math.min(MeasureSpec.getSize(w),dp(500)),MeasureSpec.EXACTLY),h);
   }
  };scroller.addView(box);
  outside.setBackgroundColor((frost?0x570f0f10:aurora?0x57091026:0x570c1415));
  outside.setOnClickListener(v->close.run());box.setClickable(true);
  FrameLayout.LayoutParams params=new FrameLayout.LayoutParams(-1,-2,Gravity.BOTTOM|Gravity.CENTER_HORIZONTAL);
  params.setMargins(dp(10),dp(12),dp(10),dp(12));outside.addView(scroller,params);
  d.setContentView(outside);d.show();
  Window w=d.getWindow();
  if(w!=null){w.setBackgroundDrawable(new ColorDrawable(Color.TRANSPARENT));w.setLayout(-1,-1);}
  outside.open(scroller,scroller,close,dp(42));
 }

 Motion.Sheet infoShade;
 LinearLayout infoCard;
 void endInfo(){
  if(infoShade==null)return;
  movement.restoreStage();
  FrameLayout shade=infoShade;infoShade=null;infoCard=null;
  shade.animate().cancel();
  if(shade.getParent() instanceof ViewGroup)((ViewGroup)shade.getParent()).removeView(shade);
 }
 void hideInfo(){
  if(infoShade==null)return;
  Motion.Sheet shade=infoShade;
  shade.close(()->{if(infoShade==shade)endInfo();});
 }
 void locate(Vault.Item x,boolean byDate){
  endInfo();
  viewer.dismiss();
  if(byDate){dayFilter=x.date.substring(0,10);go(ON_DAY);}
  else{album=x.album;go(1);}
  for(int i=0;i<shown.size();i++)if(shown.get(i).key().equals(x.key())){
   positionTile(i,grid.getHeight()/2);
   break;
  }
 }
 void infoLink(LinearLayout parent,String label,String value,Runnable act){
  LinearLayout r=row(false);pad(r,14,10);r.setMinimumHeight(dp(54));r.setBackground(fill(bg,16));
  TextView key=text(label,14,muted,false),data=text(value,15,fg,true);
  int room=Math.min(dp(520),viewerBody.getWidth()-dp(20))-dp(94);
  boolean stack=key.getPaint().measureText(label)+data.getPaint().measureText(value)>room;
  if(stack){
   LinearLayout words=row(true);words.addView(key);data.setPadding(0,dp(3),0,0);
   words.addView(data);
   add(r,words,0,-2,1,0);
  }else{
   r.addView(key);data.setGravity(Gravity.END);add(r,data,0,-2,1,0);
  }
  add(r,Ui.icon(this,"next",17,muted),dp(18),dp(18),0,4);
  r.setOnClickListener(a->act.run());r.setContentDescription(label+"，"+value);
  add(parent,r,-1,-2,0,4);
 }
 void showInfo(){
  if(viewerBody==null||sequence==null||infoShade!=null||photo!=null&&photo.closing)return;
  final Vault.Item x=sequence.get(at);
  Motion.Sheet shade=new Motion.Sheet(this);infoShade=shade;
  shade.setBackgroundColor((frost?0x590f0f10:aurora?0x59050820:0x59060e10));shade.setOnClickListener(v->hideInfo());
  LinearLayout card=infoCard=row(true);card.setClickable(true);card.setBackground(Ui.panel(this,26));
  card.setGravity(Gravity.CENTER_HORIZONTAL);
  View handle=new View(this);handle.setBackground(fill(line,5));
  add(card,handle,dp(42),dp(5),0,9);
  LinearLayout top=row(false);pad(top,18,0);
  TextView name=text(x.name,18,fg,true);name.setSingleLine();name.setEllipsize(TextUtils.TruncateAt.MIDDLE);
  add(top,name,0,-2,1,0);
  TextView done=headerIcon("close","关闭详情",this::hideInfo);top.addView(done,dp(44),dp(48));
  card.addView(top);
  ScrollView scroll=new ScrollView(this);LinearLayout body=row(true);pad(body,14,10);
  int width=Math.min(dp(520),Math.max(dp(210),viewerBody.getWidth()-dp(20)));
  if(name.getPaint().measureText(x.name)+dp(44)+top.getPaddingLeft()+top.getPaddingRight()>width){
   name.setText(x.video?"视频资料":"照片资料");
   TextView filename=text(x.name,15,fg,true);filename.setPadding(dp(4),0,dp(4),dp(6));body.addView(filename);
  }
  String place=areas.optString(x.tag,"").trim();
  String meta=(x.video?"视频":"照片")+String.format(Locale.CHINA,"    %.2f MB",x.size/1e6);
  if(x.video&&x.seconds>0)meta+=String.format(Locale.ROOT,"    %d:%02d",x.seconds/60,x.seconds%60);
  if(kept(x))meta+="    手机保留";
  if(favorite(x))meta+="    已收藏";
  TextView more=text(meta,14,muted,false);more.setPadding(dp(4),0,dp(4),dp(8));body.addView(more);
  if(!place.isEmpty()){
   TextView loc=text(place,17,fg,true);pad(loc,4,5);body.addView(loc);
  }
  if(!x.video){
   LinearLayout turn=row(false);
   String[] names={"旋转","镜像","复位"};
   for(int k=0;k<names.length;k++){
    final int op=k;
    TextView control=button(names[k],false,()->{
     if(photo!=null&&!photo.closing){photo.orient(op==0?1:0,op==1);hideInfo();}
    });
    control.setContentDescription(op==0?"顺时针旋转 90 度":op==1?"左右翻转":"恢复原方向和大小");
    add(turn,control,0,dp(48),1,3);
   }
   body.addView(turn);
  }
  infoLink(body,"查看当天",x.date+(x.dateSource.isEmpty()?"":"    "+x.dateSource),()->locate(x,true));
  infoLink(body,"所在相册",x.album,()->locate(x,false));
  if(!x.video){
   TextView share=button("分享（移除定位）",false,()->ShareFile.share(this,x));
   add(body,share,-1,-2,0,4);
   TextView match=button("查找相似照片",true,()->{endInfo();findSimilar(x);});
   match.setMinimumHeight(dp(48));add(body,match,-1,-2,0,4);
  }
  scroll.addView(body);add(card,scroll,-1,-2,1,0);
  FrameLayout.LayoutParams lp=new FrameLayout.LayoutParams(width,-2,Gravity.BOTTOM|Gravity.CENTER_HORIZONTAL);
  lp.setMargins(0,dp(12),0,dp(12));shade.addView(card,lp);
  shade.setAlpha(Motion.enabled()?0:1);viewerBody.addView(shade,new FrameLayout.LayoutParams(-1,-1));
  shade.post(()->{
   if(infoShade==shade&&viewerBody!=null){
    if(stage!=null&&player==null){
     shade.follow=stage;shade.limit=viewerBody.getHeight();
    }
    shade.open(card,scroll,this::hideInfo,card.getHeight()+dp(12));
   }
  });
  done.requestFocus();
 }

 final AlbumMotion movement=new AlbumMotion(this);
 final KeepSelection selection=new KeepSelection();
 TextView coverSearch,coverFilter;
 TextView heading,findButton,chooseButton,extra,allButton,assistantPick,addKeep,removeKeep;
 LinearLayout head,find,strip,selectionTop,selectionBottom;
 TextView selectionCount;
 void go(int target){
  stopSelection();if(target==1)deck.openDetail(1);
  else if(target==0&&deck.detail>=0){deck.open(0);return;}
  tab=target;
  if(target==5||target==6)resultTitle=target==5?"疑似证件":"手机保留";
  hideSearch();setQuery("");note("");
 }
 // Animate the field and date shortcuts as one row group. No bitmap of the gallery is captured.
 final class SearchTray extends LinearLayout{
  float fraction=1;
  android.animation.ValueAnimator tween;
  boolean closing;
  Runnable onHidden;
  void collapse(){if(onHidden!=null)onHidden.run();else if(find==this)hideSearch();}
  SearchTray(){super(Main.this);setOrientation(VERTICAL);setClipChildren(true);}
  protected void onMeasure(int w,int h){
   super.onMeasure(w,h);
   setMeasuredDimension(getMeasuredWidth(),Math.round(getMeasuredHeight()*fraction));
  }
  void reset(){
   if(tween!=null){tween.removeAllListeners();tween.cancel();tween=null;}
   closing=false;fraction=1;setAlpha(1);setTranslationY(0);requestLayout();
  }
  void reveal(boolean open){
   float from=tween!=null?fraction:open?0:1;
   reset();
   if(!Motion.enabled()||!isAttachedToWindow()||(!open&&getHeight()==0)){
    if(!open)collapse();return;
   }
   closing=!open;fraction=from;
   tween=android.animation.ValueAnimator.ofFloat(from,open?1:0);
   tween.setDuration(open?225:190);tween.setInterpolator(Motion.OUT);
   tween.addUpdateListener(a->{
    fraction=(float)a.getAnimatedValue();setAlpha(fraction);
    setTranslationY(-dp(6)*(1-fraction));requestLayout();
   });
   tween.addListener(new android.animation.AnimatorListenerAdapter(){
    public void onAnimationEnd(android.animation.Animator a){
     tween=null;
     if(!open)collapse();
    }
   });tween.start();
  }
 }
 void searchStyle(boolean expanded){
  heading.setTextSize(expanded?20:headerSize());
  searchState(findButton,expanded,"搜索");
  searchState(coverSearch,expanded,"搜索");
 }
 void hideSearch(){
  if(find.getVisibility()!=View.GONE||search.hasFocus()||((SearchTray)find).tween!=null){
   ((SearchTray)find).reset();find.setVisibility(View.GONE);searchStyle(false);search.clearFocus();
  }
  getSystemService(android.view.inputmethod.InputMethodManager.class).hideSoftInputFromWindow(root.getWindowToken(),0);
 }
 void searchPanel(){
  SearchTray tray=(SearchTray)find;
  if(find.getVisibility()==View.VISIBLE&&!tray.closing){
   search.setText("");search.clearFocus();
   getSystemService(android.view.inputmethod.InputMethodManager.class).hideSoftInputFromWindow(root.getWindowToken(),0);
   tray.reveal(false);return;
  }
  find.setVisibility(View.VISIBLE);searchStyle(true);tray.reveal(true);search.requestFocus();
  search.post(()->{if(tray.isShown()&&!tray.closing)getSystemService(android.view.inputmethod.InputMethodManager.class).showSoftInput(search,0);});
 }
 boolean settingQuery;
 final Map<String,TextView> timeChips=new LinkedHashMap<>();
 void setQuery(String value){
  settingQuery=true;
  try{if(!value.contentEquals(search.getText()))search.setText(value);}finally{settingQuery=false;}
  filter();
 }
 boolean compactWindow(int width,int height){
  return width>=dp(480)&&height<dp(460)&&width>height;
 }
 boolean shortWide(){
  Configuration c=getResources().getConfiguration();
  return c.screenHeightDp<460&&c.screenWidthDp>=480&&c.screenWidthDp>c.screenHeightDp;
 }
 void alignSearch(){
  boolean side=shortWide();
  find.setOrientation(side?LinearLayout.HORIZONTAL:LinearLayout.VERTICAL);
  for(int i=0;i<find.getChildCount();i++){
   View child=find.getChildAt(i);
   child.setLayoutParams(side?new LinearLayout.LayoutParams(0,-2,i==0?1.15f:1):new LinearLayout.LayoutParams(-1,-2));
  }
  heading.setTextSize(headerSize());
 }
 int renderedTab=-1,renderedSlot=-1;
 int homePages=HomeSwipe.ALL;
 static final String[] DESTINATIONS={"照片","相册","人物","保留","管理","AI"};
 boolean visiblePage(int i){return HomeSwipe.shown(homePages,i);}
 int home(){return HomeSwipe.first(homePages);}
 View destination(int i){return filters.getChildAt(HomeSwipe.position(homePages,i));}
 int readPages(){
  SharedPreferences prefs=getSharedPreferences(LOOK,0);
  Object raw=prefs.getAll().get("homePages");
  int pages=raw instanceof Integer?HomeSwipe.valid((int)raw):HomeSwipe.ALL;
  // Older versions had no switch for AI, including five-page masks without the AI bit.
  if(!prefs.contains("aiPageOptional"))pages|=1<<HomeSwipe.AI;
  if(prefs.contains("previousPages")||(raw!=null&&!Integer.valueOf(pages).equals(raw)))
   prefs.edit().remove("previousPages").putInt("homePages",pages).apply();
  return pages;
 }
 void savePages(int value){
  if(value<1||value>HomeSwipe.ALL||selection.active||viewer!=null)return;
  value=HomeSwipe.valid(value);
  if(value==homePages)return;
  getSharedPreferences(LOOK,0).edit().putBoolean("aiPageOptional",true).putInt("homePages",value).apply();
  homePages=value;
  renderedTab=renderedSlot=-1;
  for(int i:new int[]{1,2,4})deck.stale[i]=true;
  deck.open(visiblePage(deck.slot)?deck.slot:home());
  nav();
 }
 Switch pageSwitch(LinearLayout group,int slot,View preview){
  LinearLayout item=row(false);item.setGravity(Gravity.CENTER_VERTICAL);
  item.setBackground(touchSurface(Color.TRANSPARENT,12));
  item.setImportantForAccessibility(View.IMPORTANT_FOR_ACCESSIBILITY_NO);
  NavIcon icon=new NavIcon(this,slot,false);
  icon.p.setColor(green);
  FrameLayout tile=new FrameLayout(this);
  tile.setBackground(fill(pale,11));
  tile.addView(icon,new FrameLayout.LayoutParams(dp(21),dp(21),Gravity.CENTER));
  add(item,tile,dp(34),dp(34),0,1);
  Switch toggle=new Switch(this,null,0);
  toggle.setText(DESTINATIONS[slot]);toggle.setTextSize(16);toggle.setTextColor(fg);
  toggle.setFocusable(true);toggle.setClickable(true);toggle.setShowText(false);
  toggle.setGravity(Gravity.CENTER_VERTICAL);toggle.setPadding(dp(10),0,0,0);
  toggle.setMinHeight(dp(60));toggle.setSwitchPadding(dp(8));toggle.setSwitchMinWidth(dp(48));
  styleSwitch(toggle);
  toggle.setBackground(touchSurface(Color.TRANSPARENT,12));
  item.setOnClickListener(v->toggle.performClick());
  add(item,toggle,0,-2,1,0);group.addView(item,-1,-2);
  toggle.setOnCheckedChangeListener((b,on)->preview.setVisibility(on?View.VISIBLE:View.GONE));
  toggle.setChecked(visiblePage(slot));
  preview.setVisibility(toggle.isChecked()?View.VISIBLE:View.GONE);
  return toggle;
 }
 void pageSettings(){
  if(activeCard!=null)return;
  pageSettingsCard().show();
 }
 PromptCard pageSettingsCard(){
  LinearLayout body=row(true);pad(body,18,4);
  LinearLayout preview=row(false);preview.setGravity(Gravity.CENTER);
  preview.setBackground(fill(bg,16));pad(preview,4,9);
  preview.setImportantForAccessibility(View.IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS);
  for(int i:HomeSwipe.ORDER){
   LinearLayout tab=row(true);tab.setGravity(Gravity.CENTER);
   NavIcon icon=new NavIcon(this,i,false);
   if(i==4){icon.p.setColor(green);tab.setBackground(fill(pale,12));}
   pad(tab,0,5);add(tab,icon,dp(20),dp(20),0,1);
   TextView name=text(DESTINATIONS[i],12,i==4?green:muted,i==4);
   name.setGravity(Gravity.CENTER);
   name.setMinimumHeight(dp(19));add(tab,name,-1,-2,0,0);
   add(preview,tab,0,-2,1,1);
  }
  body.addView(preview,-1,-2);
  Prompt.line(this,body,"照片、相册和管理始终显示",muted,false);
  LinearLayout choices=Prompt.group(this,body);
  Switch people=pageSwitch(choices,2,preview.getChildAt(2));
  Prompt.groupGap(this,choices);
  Switch kept=pageSwitch(choices,3,preview.getChildAt(3));
  Prompt.groupGap(this,choices);
  Switch ai=pageSwitch(choices,HomeSwipe.AI,preview.getChildAt(HomeSwipe.position(HomeSwipe.ALL,HomeSwipe.AI)));
  Prompt.line(this,body,"隐藏页面不影响分组、原件保护和对话记录。",muted,false);
  PromptCard dialog=new PromptCard(this,"页面显示",body,"恢复默认",()->{
   people.setChecked(true);kept.setChecked(true);ai.setChecked(true);
  },"取消","保存",null);
  dialog.positive.setOnClickListener(v->{
   int pages=HomeSwipe.FIXED|(ai.isChecked()?1<<HomeSwipe.AI:0)|(people.isChecked()?1<<2:0)|(kept.isChecked()?1<<3:0);
   dialog.dismiss();savePages(pages);
  });
  return dialog;
 }
 // Rounded touch feedback stays in the navigation control. Nothing runs on the photo grid.
 RippleDrawable touchSurface(int base,int radius){
  return new RippleDrawable(android.content.res.ColorStateList.valueOf((green&0xffffff)|0x24000000),
    fill(base,radius),fill(white,radius));
 }
 AppUpdate updater;
 void nav(){
  if(updater!=null)updater.schedule();
  int count=Integer.bitCount(homePages);
  if(renderedSlot==deck.current()&&renderedTab==tab&&filters.getChildCount()==count)return;
  final boolean build=renderedTab<0||filters.getChildCount()!=count;
  renderedTab=tab;renderedSlot=deck.current();
  if(build){
   filters.removeAllViews();
   String[] labels=DESTINATIONS;
   boolean side=shortWide();
   for(int i:HomeSwipe.ORDER){
    if(!visiblePage(i))continue;
    final int slot=i;
    LinearLayout dest=row(!side);dest.setGravity(Gravity.CENTER);
    dest.setBackground(new RippleDrawable(android.content.res.ColorStateList.valueOf((green&0xffffff)|0x24000000),
            null,fill(white,Motion.Dock.RADIUS)));
    int iconSize=dp(side?23:22);
    add(dest,new NavIcon(this,i,false),iconSize,iconSize,0,0);
    TextView label=text(labels[i],side?13:12,muted,false);label.setGravity(Gravity.CENTER);
    label.setMaxLines(1);label.setEllipsize(TextUtils.TruncateAt.END);
    if(side)label.setPadding(dp(6),0,0,0);else label.setPadding(0,dp(2),0,0);
    add(dest,label,side?-2:-1,-2,0,0);dest.setContentDescription(labels[i]);
    dest.setOnClickListener(z->deck.open(slot));
    dest.setMinimumHeight(dp(side?46:54));pad(dest,0,6);
    add(filters,dest,0,-2,1,0);
   }
  }
  int current=HomeSwipe.position(homePages,deck.current());
  if(!selection.active&&deck.detail<0)filters.setVisibility(count>1&&current>=0?View.VISIBLE:View.GONE);
  for(int i=0;i<count;i++){
   LinearLayout dest=(LinearLayout)filters.getChildAt(i);
   boolean active=current==i;
   if(!build && active==dest.isSelected())continue;
   dest.setSelected(active);
   if(aurora&&active&&!build)Aurora.pop(dest.getChildAt(0));
   ((NavIcon)dest.getChildAt(0)).highlight(this,active);
   TextView label=(TextView)dest.getChildAt(1);
   label.setTextColor(active?(aurora?white:green):muted);
   label.setTypeface(active?Typeface.DEFAULT_BOLD:Typeface.DEFAULT);
  }
  ((Motion.Dock)filters).select(Math.max(0,current),build);
  if(aurora&&light!=null&&!build&&deck.mainGrid())light.flash();
  heading.setText(tab==1?"我的相册":tab==2?"视频":tab==3?"人物":tab==4?(resultTitle.startsWith("相册 · ")?"我的相册":resultTitle.startsWith("资料库 · ")?"资料库":"画面搜索"):tab==5?"疑似证件":tab==6?"手机保留":tab==FAVORITES?"个人收藏":tab==SHOTS?"截屏":tab==STILLS?"仅照片":tab==ON_DAY?"当天照片":"全部照片");
  if(tab==1&&!album.isEmpty())heading.setText(albumLabel(album));
  if(tab==3&&!resultTitle.isEmpty())heading.setText(resultTitle);
  if(tab==4&&(resultTitle.startsWith("相册 · ")||resultTitle.startsWith("资料库 · ")))heading.setText(displayScope(resultTitle));
  assistantPick.setVisibility(visiblePage(HomeSwipe.AI)?View.VISIBLE:View.GONE);
  boolean scopedAssistant=visiblePage(HomeSwipe.AI)&&(tab==1||tab==4&&resultTitle.startsWith("相册 · "));
  extra.setVisibility(scopedAssistant||tab==0&&!photoHeader||tab==2||tab>=5?View.VISIBLE:View.GONE);
  extra.setText(tab==6?"疑似证件":tab==5?"全部保留":tab==0&&vault.pref.getBoolean("hideShots",false)?"已筛选":"筛选");
  if(scopedAssistant||tab==5||tab==6)extra.setCompoundDrawablesRelative(null,null,null,null);
  else Ui.end(this,extra,"down");
  if(scopedAssistant)extra.setText("AI 选片");
  extra.setOnClickListener(v->{if(scopedAssistant)AlbumAssistant.open(this,"album");else if(tab==5||tab==6)go(tab==6?5:6);else collections();});
 }
 LinearLayout section(LinearLayout container,String label){
  TextView title=text(label,15,muted,true);title.setPadding(dp(2),dp(14),0,dp(7));container.addView(title);
  LinearLayout card=row(true);card.setBackground(Ui.panel(this,18));container.addView(card);return card;
 }
 void appearancePicker(LinearLayout box){
  LinearLayout styles=row(false);pad(styles,4,4);box.addView(styles);
  for(int i=0;i<3;i++){
   final boolean effect=i==0,glass=i==2,selected=effect==aurora&&glass==frost;
   TextView v=button(glass?"磨砂":effect?"极光":"经典",false,()->{
    if(selected)return;
    if(busy){toast("请等当前操作完成后再切换外观");return;}
    getSharedPreferences(LOOK,MODE_PRIVATE).edit().putBoolean("aurora",effect).putBoolean("frost",glass).apply();
    switchSkin(appearance);
   });
   pad(v,3,7);v.setSelected(selected);v.setTextColor(selected?(aurora?white:accentInk):fg);v.setMinimumHeight(dp(44));
   v.setBackground(selected?(aurora?Aurora.button(dp(16)):touchSurface(green,16)):touchSurface(Color.TRANSPARENT,16));
   add(styles,v,0,-2,1,2);
  }
  RadioGroup group=new RadioGroup(this);group.setBaselineAligned(false);
  Configuration cfg=getResources().getConfiguration();
  boolean stack=cfg.screenWidthDp-50<3*(56*cfg.fontScale+12);
  group.setOrientation(stack?LinearLayout.VERTICAL:LinearLayout.HORIZONTAL);
  pad(group,4,3);box.addView(group);
  for(Appearance mode:Appearance.values()){
   boolean active=mode==appearance;
   RadioButton b=new RadioButton(this,null,0);b.setClickable(true);b.setFocusable(true);
   b.setId(View.generateViewId());b.setText(mode.label);b.setTextSize(14);
   b.setButtonDrawable((Drawable)null);b.setGravity(Gravity.CENTER);
   b.setMinWidth(0);b.setMinimumWidth(0);b.setMinimumHeight(dp(44));pad(b,4,8);
   b.setTextColor(active?accentInk:fg);b.setBackground(touchSurface(active?green:Color.TRANSPARENT,14));
   if(active)b.setTypeface(Typeface.DEFAULT_BOLD);
   group.addView(b,new RadioGroup.LayoutParams(stack?-1:0,-2,stack?0:1));
   if(active)b.setChecked(true);
  }
  group.setOnCheckedChangeListener((g,id)->{
   int i=g.indexOfChild(g.findViewById(id));
   if(i<0)return;
   Appearance next=Appearance.values()[i];
   if(appearance==next)return;
   if(busy){g.check(g.getChildAt(appearance.ordinal()).getId());toast("请等当前操作完成后再切换外观");return;}
   g.setOnCheckedChangeListener(null);
   getSharedPreferences(LOOK,MODE_PRIVATE).edit().putString("mode",next.key).apply();
   switchSkin(next);
  });
 }
 void manage(){deck.open(4);}
 View managementHome(){
  ScrollView scroll=new ScrollView(this){
   boolean first=true;
   @Override protected void onLayout(boolean changed,int l,int t,int r,int b){
    super.onLayout(changed,l,t,r,b);
    if(first){first=false;scrollTo(0,deck.tops[4]);}
   }
   @Override protected void onMeasure(int w,int h){
    // A real viewport above the dock keeps both fling range and hit tests
    // independent of vendor-specific ScrollView padding behavior.
    int height=Math.max(1,MeasureSpec.getSize(h)-dockInset);
    super.onMeasure(w,MeasureSpec.makeMeasureSpec(height,MeasureSpec.getMode(h)));
   }
  };
  scroll.setClipToPadding(false);scroll.setVerticalScrollBarEnabled(false);
  scroll.setOverScrollMode(View.OVER_SCROLL_IF_CONTENT_SCROLLS);
  // Keep the backdrop stationary during a fling and let the dock float above the cards.

  LinearLayout body=row(true);body.setPadding(dp(16),0,dp(16),dp(24));scroll.addView(body);
  homeTitle(body,"相册管理");
  TextView helpLink=button("",false,this::tour);helpLink.setTag("openGuide");
  helpLink.setContentDescription("使用教程");headerAction(helpLink,"help");
  ((LinearLayout)body.getChildAt(0)).addView(helpLink,dp(46),dp(46));
  LinearLayout devices=row(true);devices.setBackground(Ui.panel(this,20));body.addView(devices,-1,-2);
  Ui.row(this,devices,"screen",online?"更新预览":"连接电脑",(online?"已连接":"离线浏览")+"    "+vault.list.size()+" 项预览",this::connectDialog).setTag("guideconnect");
  Ui.row(this,devices,"wifi","Wi-Fi 增量备份",null,()->new Wireless(this).dialog()).setTag("guidebackup");
  Ui.row(this,devices,"import","导入离线包",null,this::pick).setTag("guideoffline");
  LinearLayout navigation=section(body,"个性化");
  Ui.row(this,navigation,"pages","页面显示",null,this::pageSettings).setTag("guidepages");
  AlbumAssistant job=deck.assistant;
  if(!visiblePage(HomeSwipe.AI)&&job!=null&&(job.busy||job.waiting)){
   Ui.row(this,navigation,"stop","停止 AI 任务",null,()->{
    if(deck.assistant==job&&(job.busy||job.waiting)){
     job.cancel();toast("已停止，已发出的请求可能仍会计费");
    }
   });
   navigation.getChildAt(navigation.getChildCount()-1).setTag("stopHiddenAI");
  }
  appearancePicker(navigation);
  updater.addRow(navigation);
  LinearLayout safe=section(body,"手机空间");
  if(visiblePage(3)){
   Ui.row(this,safe,"keep","手机保留",null,()->deck.open(3));Ui.row(this,safe,"lock","疑似证件",null,()->{deck.open(3);go(5);}).setTag("guidedocuments");
  }
  Ui.row(this,safe,"space","释放空间",null,this::spaceDialog).setTag("guidespace");
  return scroll;
 }
 void startSelection(int first){
  if(busy||shown.isEmpty()){toast(busy?"正在同步，请稍候":"当前没有可选择的照片");return;}
  movement.expandDock();selection.begin();if(first>=0&&first<shown.size())selection.toggle(shown.get(first).tag);
  hideSearch();head.setVisibility(View.GONE);strip.setVisibility(View.GONE);filters.setVisibility(View.GONE);
  selectionTop.setVisibility(View.VISIBLE);selectionBottom.setVisibility(View.VISIBLE);refreshSelection();if(guide==null)Motion.rise(selectionBottom,dp(65),180);
  // The switch out of the cover layout can recycle the tapped cell in this very frame.
  if(first>=0&&first<shown.size()&&Motion.enabled()){
   Vault.Item tapped=shown.get(first);
   grid.getViewTreeObserver().addOnPreDrawListener(new ViewTreeObserver.OnPreDrawListener(){
    public boolean onPreDraw(){
     grid.getViewTreeObserver().removeOnPreDrawListener(this);
     if(selection.active&&selection.has(tapped.tag)){
      View cell=grid.findViewWithTag(tapped);
      if(cell instanceof GridAdapter.PhotoCell){
       cell.animate().cancel();cell.setScaleX(1);cell.setScaleY(1);
       cell.animate().scaleX(.91f).scaleY(.91f).setDuration(155).setInterpolator(Motion.OUT).start();
      }
     }
     return true;
    }
   });
  }
 }
 void stopSelection(){
  if(!selection.active)return;((PinchGrid)grid).endDrag(false);selection.end();
  selectionTop.setVisibility(View.GONE);selectionBottom.setVisibility(View.GONE);
  head.setVisibility(View.VISIBLE);strip.setVisibility(View.VISIBLE);filters.setVisibility(deck.detail<0&&Integer.bitCount(homePages)>1?View.VISIBLE:View.GONE);
  if(!q.isEmpty()){find.setVisibility(View.VISIBLE);searchStyle(true);updateTimes();}
  adapter.updateVisible();
 }
 void toggleItem(int i){
  if(i<0||i>=shown.size())return;
  if(selection.active){selection.toggle(shown.get(i).tag);if(selection.count()==0)stopSelection();else refreshSelection();}
  else show(i);
 }
 // Increment only during a contiguous drag. All other changes recount, including
 // cancel, changing the document set or returning from the background.
 int marked,stars;
 final KeepSelection.Changed tally=(tag,delta)->{
  if(vault.pref.getBoolean("keep.".concat(tag),false)||(docs.optInt(tag,0)==1&&!vault.pref.getBoolean("ordinary.".concat(tag),false)))marked+=delta;
  if(protectedFavorite(tag))stars+=delta;
 };
 void refreshSelection(){
  countSelection();
  displaySelection(false);
 }
 void countSelection(){
  marked=stars=0;
  for(String tag:selection.tags())tally.accept(tag,1);
 }
 void displaySelection(boolean drag){
  int n=selection.count();
  if(!drag||markSelected.isSelected()!=(n>0&&stars==n))markHeart(markSelected,n>0&&stars==n);
  markSelected.setEnabled(n>0);
  markSelected.setAlpha(n==0?.4f:1f);
  String label="已选 "+n+" 项";
  if(!label.contentEquals(selectionCount.getText()))selectionCount.setText(label);
  String action=n==shown.size()?"清空":"全选";
  if(!action.contentEquals(allButton.getText()))allButton.setText(action);
  addKeep.setEnabled(n>marked);removeKeep.setEnabled(marked>0);
  addKeep.setAlpha(n>marked?1f:.38f);removeKeep.setAlpha(marked>0?1f:.38f);
  adapter.updateVisible(drag);
 }
 void changeKeep(boolean add){
  if(!selection.active)return;
  Set<String> existing=new HashSet<>();int docsCount=0;
  for(Vault.Item x:shown)if(selection.has(x.tag)){
   if(kept(x))existing.add(x.tag);
   if(suspect(x))docsCount++;
  }
  List<String> tags=selection.changes(existing,add);
  if(tags.isEmpty())return;
  String note=add?"今后释放空间时，会跳过这些手机原件。":"仅移除保留标记，不会删除文件。下次清理时这些项目可能出现在可选列表。";
  if(!add&&docsCount>0)note="其中 "+docsCount+" 项会移出手机的疑似证件列表。所选原件将失去保留保护，清理时可能被选中。不会删除原件或修改电脑分类。";
  new Prompt(this,!add).setTitle((add?"添加到手机保留":"取消手机保留")+"  "+tags.size()+" 项")
   .setMessage(note).setNegativeButton("返回",null).setPositiveButton(add?"确认添加":"确认取消保留",(d,i)->{
    if(!selection.active)return;
    SharedPreferences.Editor edit=vault.pref.edit();
    for(String tag:tags){
     if(add)edit.putBoolean("keep."+tag,true);else edit.remove("keep."+tag);
     if(!add&&docs.optInt(tag,0)==1)edit.putBoolean("ordinary."+tag,true);else edit.remove("ordinary."+tag);
    }
    edit.apply();
    int first=adapter.photoAt(grid.getFirstVisiblePosition());stopSelection();
    if(tab>=5){filter();if(!shown.isEmpty())grid.setSelectionFromTop(adapter.rowAt(first),0);}
    toast((add?"已保留 ":"已取消保留 ")+tags.size()+" 项");
   }).show();
 }
 TextView group,progress,empty,emptyTitle,emptyAction;
 EditText search;
 List<Vault.Item> shown=new ArrayList<>();
 String album="",q="";
 int tab=0;
 boolean busy=false,online=false,autoAttempted;
 Handler handler=new Handler(Looper.getMainLooper());
 GridAdapter adapter=new GridAdapter();
 int dp(int n){return Math.round(n*getResources().getDisplayMetrics().density);}
 LinearLayout row(boolean vertical){
  LinearLayout l=new LinearLayout(this);l.setOrientation(vertical?LinearLayout.VERTICAL:LinearLayout.HORIZONTAL);
  // Mixed font sizes, icons and padded controls share a centre line, not a text baseline.
  l.setBaselineAligned(false);l.setGravity(Gravity.CENTER_VERTICAL);return l;
 }
 int lineHeight(int minDp,int sp,int extraDp){
  return Math.max(dp(minDp),Math.round(getResources().getDisplayMetrics().scaledDensity*sp*1.48f)+dp(extraDp));
 }
 void styleInput(EditText field,String hint){
  field.setImeOptions(field.getImeOptions()|android.view.inputmethod.EditorInfo.IME_FLAG_NO_EXTRACT_UI);
  field.setHint(hint);field.setTextSize(16);field.setSingleLine(true);
  field.setIncludeFontPadding(false);field.setTextColor(fg);field.setHintTextColor(muted);
  field.setGravity(Gravity.CENTER_VERTICAL|Gravity.START);
  field.setBackground(fill(Ui.tint(this,night?29:20),16));pad(field,15,9);
  field.setMinimumHeight(lineHeight(48,16,10));
 }
 // No resting surface. Primary actions use the active theme's ink, even over the photo wash.
 int headerSize(){return shortWide()?20:23;}
 int headerInk(boolean primary){return primary?green:frost?muted:fg;}
 void searchState(TextView v,boolean expanded,String label){
  v.setContentDescription(expanded?"收起搜索":label);
  v.setTooltipText(v.getContentDescription());
  v.setCompoundDrawableTintList(android.content.res.ColorStateList.valueOf(headerInk(expanded)));
 }
 void headerAction(TextView v,String icon){
  boolean primary=icon.equals("multiSelect")||icon.equals("albumAdd")||icon.equals("compose");
  Ui.symbol(this,v,icon,headerInk(primary));
  v.setTooltipText(v.getContentDescription());
 }
 TextView headerIcon(String icon,String label,Runnable action){
  TextView v=button("",false,action);
  v.setContentDescription(label);
  headerAction(v,icon);
  return v;
 }
 void headerBackground(LinearLayout bar){
  if(aurora)bar.setBackground(new Aurora(this,night,ribbon));
 }
 void homeTitle(LinearLayout body,String label){
  LinearLayout bar=row(false);bar.setGravity(Gravity.CENTER_VERTICAL);
  bar.setBaselineAligned(false);headerBackground(bar);
  bar.setPadding(dp(16),dp(8),dp(16),0);
  TextView title=text(label,headerSize(),fg,true);title.setTag("pageTitle");
  title.setSingleLine();title.setGravity(Gravity.START|Gravity.CENTER_VERTICAL);
  title.setEllipsize(TextUtils.TruncateAt.END);title.setMinimumHeight(dp(46));
  add(bar,title,0,ViewGroup.LayoutParams.WRAP_CONTENT,1,0);
  LinearLayout.LayoutParams params=new LinearLayout.LayoutParams(-1,-2);
  params.setMargins(-dp(16),0,-dp(16),dp(8));
  body.setClipToPadding(false);body.addView(bar,params);
 }
 void subHeader(LinearLayout body,Dialog dialog,String title){
  LinearLayout bar=row(false);
  TextView back=button("",false,dialog::dismiss);back.setContentDescription("返回");headerAction(back,"back");
  bar.addView(back,dp(46),dp(46));
  TextView name=text(title,20,fg,true);name.setMaxLines(1);name.setEllipsize(TextUtils.TruncateAt.END);
  add(bar,name,0,-2,1,12);body.addView(bar);
 }
 TextView directoryAction(LinearLayout parent,String icon,String title,Runnable fn){
  TextView item=headerIcon(icon,title,fn);
  ((LinearLayout)parent.getChildAt(0)).addView(item,dp(44),dp(46));return item;
 }
 void directorySearch(LinearLayout parent,EditText edit,String hint){
  edit.setTag("query");styleInput(edit,hint);edit.setSingleLine(true);
  SearchTray tray=new SearchTray();tray.addView(edit,-1,-2);
  tray.setVisibility(View.GONE);parent.addView(tray,-1,-2);
  tray.onHidden=()->{tray.reset();tray.setVisibility(View.GONE);edit.setText("");};
  TextView toggle=directoryAction(parent,"search",hint,()->{});
  toggle.setTag("toggleSearch");
  toggle.setOnClickListener(v->{
   boolean opening=tray.getVisibility()!=View.VISIBLE||tray.closing;
   android.view.inputmethod.InputMethodManager ime=getSystemService(android.view.inputmethod.InputMethodManager.class);
   if(opening){
    tray.setVisibility(View.VISIBLE);tray.reveal(true);edit.requestFocus();
    edit.post(()->{if(edit.isShown())ime.showSoftInput(edit,0);});
   }else{
    ime.hideSoftInputFromWindow(edit.getWindowToken(),0);
    edit.clearFocus();tray.reveal(false);
   }
   searchState(toggle,opening,hint);
  });
 }
 void pad(View v,int x,int y){v.setPadding(dp(x),dp(y),dp(x),dp(y));}
 TextView text(String s,int size,int color,boolean bold){
  TextView t=new TextView(this,null,0);t.setText(s);t.setTextSize(size);t.setTextColor(color);t.setIncludeFontPadding(false);
  if(bold)t.setTypeface(Typeface.DEFAULT_BOLD);return t;
 }
 GradientDrawable fill(int color,int radius){
  if(frost&&radius>0){
   if(color==surface)return Frost.sheet(this,radius,radius>=22?226:154);
   if(color==pale)return Frost.chip(this,radius);
   if(color==bg)return Frost.sheet(this,radius,127);
  }
  GradientDrawable d=new GradientDrawable();d.setColor(color);d.setCornerRadius(dp(radius));return d;
 }
 TextView button(String s,boolean dark,Runnable act){
  TextView v=text(s,14,dark?accentInk:fg,dark);
  int tint=dark?accentInk:green;
  v.setBackground(new RippleDrawable(android.content.res.ColorStateList.valueOf((tint&0xffffff)|0x21000000),
    fill(dark?green:pale,15),fill(white,15)));
  pad(v,14,9);v.setMinimumHeight(dp(44));
  v.setGravity(Gravity.CENTER);v.setOnClickListener(e->act.run());return v;
 }
 void add(LinearLayout l,View v,int w,int h,float weight,int margin){
  LinearLayout.LayoutParams p=new LinearLayout.LayoutParams(w,h,weight);p.setMargins(dp(margin),dp(margin),dp(margin),dp(margin));l.addView(v,p);
 }
 void toast(String s){Toast.makeText(this,s,Toast.LENGTH_LONG).show();}
 String reason(Throwable e){
  if(e instanceof javax.net.ssl.SSLException)return "未通过电脑证书验证，请检查是否为配套电脑和手机时间";
  if(e instanceof SocketTimeoutException||e instanceof ConnectException||e instanceof NoRouteToHostException||e instanceof SocketException)return "请确认电脑已开启连接或待命。同一局域网无法互通时可用热点，使用流量时两端需连接 Tailscale。";
  return e.getMessage()!=null?e.getMessage():"读取失败，请重试";
 }
 void ui(Runnable r){runOnUiThread(()->{if(!isFinishing()&&!isDestroyed())r.run();});}
 TideOpening opening;
 public void onCreate(Bundle b){
  applySkin();
  super.onCreate(b);
  BrowseState savedBrowse=(BrowseState)getLastNonConfigurationInstance();
  try{vault=new Vault(this);updater=new AppUpdate(this);}catch(Exception e){toast(reason(e));finish();return;}
  homePages=readPages();
  boolean intro=TideOpening.launch(getIntent(),b!=null||savedBrowse!=null);
  buildHome(savedBrowse==null&&!intro);
  if(savedBrowse!=null&&savedBrowse.slot==4)deck.restore(4,-1);
  setContentView(root);
  filter();
  jobs.execute(()->{
   try{vault.load();}catch(Exception e){ui(()->toast(reason(e)));}
   try{loadAreas(false);}catch(Exception ignored){}
   try{updateDocs(false);}catch(Exception ignored){}
   try{loadPeople(vault.savedPeople());}catch(Exception ignored){}
   ui(()->{resumeBrowse(savedBrowse);if(opening!=null)opening.loaded();deck.invalidatePage(1);deck.invalidatePage(4);if(!busy&&!vault.token().isEmpty())checkOnline();});
  });
  // Start catalog I/O before building the overlay. No new Activity or timer gates I/O.
  if(intro){
   opening=new TideOpening(this);
   addContentView(opening,new FrameLayout.LayoutParams(-1,-1));
  }
  usbSync(getIntent());
 }
 // Manual appearance controls live on the management page. Replace its themed
 // view tree synchronously, without relaunching, rereading the catalog or
 // briefly selecting Photos. Keep the existing adapter, caches and session.
 void switchSkin(Appearance next){
  if(opening!=null)opening.dismiss(false);
  handler.removeCallbacks(checkAppearance);
  deck.remember();
  GridAnchor timeline=deck.timelineAnchor;
  int[] rows=deck.rows.clone(),tops=deck.tops.clone();
  CharSequence count=group.getText(),status=taskLabel;
  boolean wasDark=night;int previousBg=bg;
  appearance=next;
  applySkin();
  ((PinchGrid)grid).resetZoom();
  grid.setOnScrollListener(null);
  // Keep the one ListView and its recycler. Its old parent and empty state
  // belong to the previous theme and must not be retained by this window.
  grid.setEmptyView(null);
  ((ViewGroup)grid.getParent()).removeView(grid);
  renderedTab=renderedSlot=pinnedIndex=-1;
  timeChips.clear();light=null;
  buildHome(false);
  deck.timelineAnchor=timeline;
  System.arraycopy(rows,0,deck.rows,0,rows.length);
  System.arraycopy(tops,0,deck.tops,0,tops.length);
  deck.restore(4,-1);
  group.setText(count);
  if(status.length()>0)note(status.toString());
  if(shown.isEmpty())emptyState();
  months.reset();
  getWindow().setBackgroundDrawable(new ColorDrawable(bg));
  setContentView(root);
  // This is the same tab after a palette change. Keep the dock at rest from frame one.
  Motion.sky(this,root,wasDark,previousBg);
 }
 void buildHome(boolean initial){
  movement.stopUnfold();
  if(assistantDock!=null)assistantDock.reset();
  // Only this stationary host paints the full home backdrop. HomeDeck slides
  // transparent pages with their own headers and cards above it.
  root=row(true);pageSurface(root);
  getWindow().setStatusBarColor(bg);getWindow().setNavigationBarColor(surface);
  int icons=View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR|View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR;
  View decor=getWindow().getDecorView();
  decor.setSystemUiVisibility(night?decor.getSystemUiVisibility()&~icons:decor.getSystemUiVisibility()|icons);
  FloatHost host=new FloatHost();add(root,host,-1,0,1,0);
  deck=new HomeDeck(this);host.addView(deck);
  head=row(false);
  if(aurora){
   light=new Aurora(this,night,ribbon);ribbon=light.field;head.setBackground(light);
   if(initial)head.post(()->{if(head.isShown()&&deck.mainGrid()&&light!=null)light.flash();});
  }

  head.setPadding(dp(16),dp(8),dp(16),0);head.setTranslationZ(2);
  compactSearch=featuredGrid=photoHeader=false;headerIndex=-1;
  backHome=button("",false,()->deck.open(deck.detail));backHome.setContentDescription("返回上一级");headerAction(backHome,"back");
  backHome.setVisibility(View.GONE);add(head,backHome,dp(42),dp(44),0,0);
  heading=text("全部照片",headerSize(),fg,true);heading.setSingleLine();heading.setEllipsize(TextUtils.TruncateAt.END);add(head,heading,0,-2,1,0);
  findButton=headerIcon("search","搜索",this::searchPanel);
  add(head,findButton,dp(44),dp(46),0,0);
  coverSearch=headerIcon("search","搜索",this::searchPanel);
  coverFilter=headerIcon("tune","筛选与照片布局",this::collections);
  coverSearch.setVisibility(View.GONE);coverFilter.setVisibility(View.GONE);
  add(head,coverSearch,dp(44),dp(46),0,0);
  add(head,coverFilter,dp(44),dp(46),0,0);
  chooseButton=headerIcon("multiSelect","选择照片",()->startSelection(-1));
  add(head,chooseButton,dp(44),dp(46),0,0);deck.timeline.addView(head);
  selectionTop=row(false);pad(selectionTop,16,8);selectionTop.setVisibility(View.GONE);
  selectionTop.addView(headerIcon("close","取消选择",this::stopSelection),dp(44),dp(46));
  selectionCount=text("",18,fg,true);selectionCount.setGravity(Gravity.CENTER);selectionCount.setSingleLine();selectionCount.setEllipsize(TextUtils.TruncateAt.END);add(selectionTop,selectionCount,0,-2,1,1);
  allButton=button("全选",false,()->{List<String> tags=new ArrayList<>();for(Vault.Item x:shown)tags.add(x.tag);selection.all(tags);countSelection();displaySelection(true);});
  assistantPick=button("AI 选片",false,()->AlbumAssistant.open(this,"selected"));
  pad(assistantPick,5,8);assistantPick.setBackground(touchSurface(Color.TRANSPARENT,18));assistantPick.setTextColor(green);selectionTop.addView(assistantPick);
  allButton.setBackground(touchSurface(Color.TRANSPARENT,18));allButton.setTextColor(green);selectionTop.addView(allButton);deck.timeline.addView(selectionTop);
  find=new SearchTray();pad(find,13,0);find.setVisibility(View.GONE);
  LinearLayout queryBar=row(false);find.addView(queryBar);
  search=new EditText(this);styleInput(search,"名字、日期、地点");
  search.setImeOptions(android.view.inputmethod.EditorInfo.IME_FLAG_NO_EXTRACT_UI|android.view.inputmethod.EditorInfo.IME_ACTION_SEARCH);
  search.setOnEditorActionListener((field,action,event)->{
   if(action!=android.view.inputmethod.EditorInfo.IME_ACTION_SEARCH)return false;
   field.clearFocus();
   getSystemService(android.view.inputmethod.InputMethodManager.class).hideSoftInputFromWindow(field.getWindowToken(),0);
   return true;
  });
  search.addTextChangedListener(new TextWatcher(){public void onTextChanged(CharSequence s,int a,int b,int c){String next=s.toString().toLowerCase(Locale.ROOT).trim();if(!next.equals(q)){q=next;if(!settingQuery)filter();}}public void beforeTextChanged(CharSequence s,int a,int b,int c){} public void afterTextChanged(Editable e){}});
  // The field hint and action both contain CJK glyphs. Use the same font metrics for fallback fonts.
  if(Build.VERSION.SDK_INT>=28)search.setFallbackLineSpacing(true);
  int queryHeight=lineHeight(48,16,14);
  add(queryBar,search,0,queryHeight,1,3);
  TextView scene=button("搜画面",true,this::sceneDialog);scene.setTextSize(15);pad(scene,9,5);scene.setBackground(touchSurface(Color.TRANSPARENT,18));scene.setTextColor(green);
  add(queryBar,scene,-2,queryHeight,0,3);
  LinearLayout quick=row(false);
  for(String when:new String[]{"往年今日","近7天","近30天","今天","昨天"}){
   TextView v=button(when,false,()->{
    String next=AlbumQuery.toggleTime(search.getText().toString(),when);
    search.setText(next);search.setSelection(next.length());
    getSystemService(android.view.inputmethod.InputMethodManager.class).hideSoftInputFromWindow(search.getWindowToken(),0);
   });
   v.setTextSize(14);pad(v,9,4);v.setBackground(touchSurface(Color.TRANSPARENT,18));v.setTextColor(muted);
   timeChips.put(when,v);
   add(quick,v,-2,lineHeight(40,14,10),0,3);
  }
  HorizontalScrollView dates=new HorizontalScrollView(this);
  dates.setHorizontalScrollBarEnabled(false);dates.addView(quick);find.addView(dates);alignSearch();deck.timeline.addView(find);
  maskDocuments=vault.pref.getBoolean("maskDocuments",true);
  fitTiles=vault.pref.getBoolean("fitTiles",false);
  roundGroups=vault.pref.getBoolean("roundGroups",true);
  wideGrid=shortWide();cols=preferredColumns();
  filters=new Motion.Dock(this);
  GradientDrawable rail=frost?Frost.sheet(this,36,217):fill((surface&0xffffff)|0xe3000000,36);
  if(!frost)rail.setStroke(Math.max(1,dp(1)),night?0x45ffffff:0xdbffffff);
  filters.setBackground(rail);filters.setClickable(true);
  pad(filters,7,7);filters.setElevation(dp(5));
  group=text("",14,muted,false);pad(group,0,6);group.setSingleLine();group.setEllipsize(TextUtils.TruncateAt.MIDDLE);
  group.setOnClickListener(v->{if(tab==3)choosePerson();else if(tab==4){if(resultTitle.startsWith("资料库 · ")||resultTitle.startsWith("相册 · "))chooseAlbum();else sceneDialog();}else if(tab==1)chooseAlbum();});
  strip=row(false);pad(strip,16,0);add(strip,group,0,-2,1,0);
  extra=button("视频",false,()->{});extra.setTextSize(13);extra.setBackgroundColor(Color.TRANSPARENT);pad(extra,10,6);extra.setMinimumHeight(dp(40));strip.addView(extra);
  colButton=button(cols+" 列",false,this::columnPicker);colButton.setTextSize(13);pad(colButton,10,4);colButton.setMinimumWidth(dp(54));colButton.setBackground(touchSurface(Color.TRANSPARENT,20));
  add(strip,colButton,-2,lineHeight(34,15,8),0,0);
  LinearLayout.LayoutParams stripParams=new LinearLayout.LayoutParams(-1,-2);
  stripParams.bottomMargin=-dp(32);strip.setTranslationZ(1);
  deck.timeline.addView(strip,stripParams);
  progress=new Motion.Task(this);
  progress.setOnClickListener(v->{taskExpanded=!taskExpanded;note(taskLabel);((Motion.Task)progress).expand();});
  FrameLayout stack=new FrameLayout(this);stack.setMotionEventSplittingEnabled(false);add(deck.timeline,stack,-1,0,1,0);
  if(grid==null)grid=new PinchGrid();
  grid.setClipToPadding(false);grid.setForeground(new Mist());grid.setDivider(null);grid.setDividerHeight(0);grid.setSelector(new ColorDrawable(Color.TRANSPARENT));
  // MonthRail overlays the list and only intercepts its handle while visible.
  grid.setVerticalScrollBarEnabled(false);grid.setPadding(0,selection.active||compactSearch?0:dp(34),0,dp(2)+dockInset);
  colButton.setContentDescription(GridScale.title(cols)+"，调整网格");if(grid.getAdapter()!=adapter)grid.setAdapter(adapter);
  else adapter.notifyDataSetChanged();
  stack.addView(grid);
  ScrollView emptyScroll=new ScrollView(this);emptyScroll.setFillViewport(true);
  LinearLayout message=row(true);message.setGravity(Gravity.CENTER);pad(message,20,10);
  emptyTitle=text("",20,fg,true);emptyTitle.setGravity(Gravity.CENTER);
  empty=text("",15,muted,false);empty.setGravity(Gravity.CENTER);empty.setLineSpacing(dp(2),1);
  message.addView(emptyTitle);add(message,empty,-1,-2,0,7);
  emptyAction=button("",false,()->{});emptyAction.setMinimumHeight(dp(48));emptyAction.setBackground(fill(pale,25));
  add(message,emptyAction,-2,-2,0,5);
  emptyScroll.setPadding(0,dp(32),0,dp(82));emptyScroll.addView(message);stack.addView(emptyScroll);grid.setEmptyView(emptyScroll);
  pinned=new FrameLayout(this);
  pinned.setClickable(true);pinned.setVisibility(View.GONE);
  pinned.addOnLayoutChangeListener((v,l,t,r,b,ol,ot,or,ob)->{
   if(b-t!=ob-ot||r-l!=or-ol)pinDay();
  });
  FrameLayout.LayoutParams dateParams=new FrameLayout.LayoutParams(-1,-2,Gravity.TOP);
  dateParams.topMargin=dp(32);stack.addView(pinned,dateParams);
  months=new MonthRail(this,stack);
  FrameLayout.LayoutParams track=(FrameLayout.LayoutParams)months.getLayoutParams();
  track.topMargin=dp(32);
  // Keep transfer feedback inside the timeline, clear of both navigation
  // and the date headers. Never change modes as a side effect of progress.
  FrameLayout.LayoutParams task=new FrameLayout.LayoutParams(-2,-2,Gravity.BOTTOM|Gravity.CENTER_HORIZONTAL);
  task.setMargins(dp(16),0,dp(16),dp(12));stack.addView(progress,task);
  grid.setOnScrollListener(new AbsListView.OnScrollListener(){public void onScrollStateChanged(AbsListView v,int s){skeletons.scrolling(s!=SCROLL_STATE_IDLE);months.scroll(s!=SCROLL_STATE_IDLE);}public void onScroll(AbsListView v,int first,int visible,int total){months.follow(adapter.photoAt(first));movement.scroll(first);pinDay();if(visible>0)adapter.prefetch(first+visible);}});
  FrameLayout.LayoutParams dock=new FrameLayout.LayoutParams(-1,-2,Gravity.BOTTOM);
  dock.setMargins(dp(11),0,dp(11),dp(12));host.addView(filters,dock);
  assistantDock=new AssistantDock(this);
  host.addView(assistantDock,new FrameLayout.LayoutParams(dp(88),dp(36),Gravity.BOTTOM|Gravity.CENTER_HORIZONTAL));
  selectionBottom=row(false);selectionBottom.setBackground(Ui.floating(this,26));pad(selectionBottom,7,7);selectionBottom.setElevation(dp(5));
  markSelected=icon(HEART,"加入个人收藏",this::selectFavorites);
  markSelected.setBackground(fill(pale,24));add(selectionBottom,markSelected,dp(48),dp(48),0,3);
  TextView addBook=button("加入相册",false,()->new Books(this).add());
  addBook.setTag("addBook");
  add(selectionBottom,addBook,0,dp(50),1,2);
  removeKeep=button("取消保留",false,()->changeKeep(false));add(selectionBottom,removeKeep,0,dp(50),1,2);
  addKeep=button("添加保留",true,()->changeKeep(true));add(selectionBottom,addKeep,0,dp(50),1,2);
  for(TextView action:new TextView[]{addBook,assistantPick,removeKeep,addKeep}){
   pad(action,5,4);action.setSingleLine();
   action.setAutoSizeTextTypeUniformWithConfiguration(10,15,1,TypedValue.COMPLEX_UNIT_SP);
  }
  addBook.setBackground(touchSurface(Color.TRANSPARENT,16));
  removeKeep.setBackground(touchSurface(Color.TRANSPARENT,16));
  selectionBottom.setVisibility(View.GONE);
  FrameLayout.LayoutParams actionDock=new FrameLayout.LayoutParams(-1,-2,Gravity.BOTTOM);
  actionDock.setMargins(dp(8),0,dp(8),dp(10));host.addView(selectionBottom,actionDock);
 }
 @Override protected void onNewIntent(Intent intent){super.onNewIntent(intent);usbSync(intent);}
 void usbSync(Intent intent){
  if(intent==null)return;
  boolean review="org.shiguang.album.REVIEW".equals(intent.getAction());
  if(!review&&!"org.shiguang.album.SYNC".equals(intent.getAction()))return;
  String id=intent.getStringExtra("job");intent.removeExtra("job");
  if(id==null||!id.matches("[a-f0-9]{32}")||vault==null)return;
  if(busy||selection.active||viewer!=null&&viewer.isShowing()||spacePopup!=null&&spacePopup.isShowing()){
   toast("请先退出多选、预览或空间检查，再重试同步");return;
  }
  if(review){new CrossReview(this,id).start();return;}
  busy=true;note("正在核对离线预览…");
  jobs.execute(()->{
   vault.usb.set(true);
   try{
    vault.get("sync/"+id+"/start",1024);
    int added=vault.sync((a,b)->ui(()->note("正在补齐预览  "+a+" / "+b)));
    loadAreas(true);updateDocs(true);loadPeople(vault.people());
    Wireless wireless=new Wireless(this);
    wireless.send("127.0.0.1:18769","sync/"+id+"/marks",wireless.marks());
    new Books(this).refresh(id);
    vault.get("sync/"+id+"/done/"+vault.list.size()+"/"+added,1024);
    ui(()->{reloadPreviews();note("");synced(head);toast("已同步 "+vault.list.size()+" 项，补齐 "+added+" 项预览");});
   }catch(Exception e){
    try{vault.get("sync/"+id+"/failed",1024);}catch(Exception ignored){}
    ui(()->{filter();note("同步未完成，请重新运行电脑导入。"+reason(e));});
   }finally{
    vault.usb.remove();
    ui(()->{busy=false;online=false;if(foreground)scheduleReconnect();else vault.tunnel.stop();});
   }
  });
 }
 // A dense landscape grid should never overwrite the user's portrait setting.
 boolean wideGrid;
 String columnKey(){return wideGrid?"columnsWide":"columns";}
 int preferredColumns(){
  int regular=GridScale.restore(vault.pref.getInt("columns",3));
  if(!wideGrid)return regular;
  // Stay within the same day/month/year grouping on first rotation.
  int fallback=regular<6?Math.min(6,regular*2):regular;
  return GridScale.restore(vault.pref.getInt(columnKey(),fallback));
 }
 int cols;
 TextView colButton;
 boolean fitTiles,roundGroups=true;
 private static final android.view.animation.Interpolator EASE=
   new android.view.animation.PathInterpolator(.22f,.78f,.25f,1);
 boolean motionEnabled(){return android.animation.ValueAnimator.areAnimatorsEnabled();}
 class PinchGrid extends ListView{
  boolean alignHeader;
  @Override public void setSelectionFromTop(int position,int offset){
   alignHeader=position==0&&offset==0;
   super.setSelectionFromTop(position,offset);
  }
  @Override protected void onMeasure(int width,int height){
   if(getPaddingTop()!=(selection.active||compactSearch?0:dp(34))||getPaddingBottom()!=dp(2)+dockInset)setPadding(getPaddingLeft(),selection.active||compactSearch?0:dp(34),getPaddingRight(),dp(2)+dockInset);
   super.onMeasure(width,height);
   // AbsListView caches list padding during measurement. Earlier calls use the previous inset.
   if(alignHeader){
    alignHeader=false;
    if(!pinching&&!adapter.rows.isEmpty()&&adapter.rows.get(0).heading)super.setSelectionFromTop(0,0);
   }
  }
  float startSpan;
  int spread=-1;
  boolean pinching,opened;
  int anchor=-1,last=-1,down=-1;
  float rawStartX,rawStartY,dragX,dragY;
  final int dragSlop=Math.max(dp(8),ViewConfiguration.get(Main.this).getScaledTouchSlop());
  boolean moved;
  int hit(float x,float y){
   int row=pointToPosition((int)x,(int)y);
   if(row<0||row>=adapter.rows.size())return -1;
   GridAdapter.DayRow r=adapter.rows.get(row);
   if(r.heading)return -1;
   LinearLayout line=(LinearLayout)getChildAt(row-getFirstVisiblePosition());
   if(line==null||line.getChildAt(0) instanceof TextView)return -1;
   for(int i=0;i<line.getChildCount()&&r.start+i<r.end;i++){
    View cell=line.getChildAt(i);
    if(x>=line.getLeft()+cell.getLeft()&&x<line.getLeft()+cell.getRight()
       &&y>=line.getTop()+cell.getTop()&&y<line.getTop()+cell.getBottom())return r.start+i;
   }
   return -1;
  }
  void beginDrag(int i){
   if(i<0||i>=shown.size()||busy||anchor>=0)return;
   if(!selection.active)startSelection(-1);
   if(!selection.active)return;
   anchor=last=i;moved=false;
   // A full refresh initialized both totals. The anchor toggles one tag.
   String tag=shown.get(i).tag;
   selection.beginRange(tag);
   tally.accept(tag,selection.has(tag)?1:-1);
   displaySelection(true);
   getParent().requestDisallowInterceptTouchEvent(true);
  }
  void updateRange(){
   int end=hit(dragX,Math.max(dp(4),Math.min(getHeight()-dp(4),dragY)));
   if(end<0||end==last||anchor<0)return;
   selection.range(anchor,last,end,i->shown.get(i).tag,tally);
   last=end;displaySelection(true);
  }
  final Runnable edge=new Runnable(){
   public void run(){
    if(anchor<0||!moved||!selection.active||!isShown())return;
    int direction=dragY<dp(55)?-1:dragY>getHeight()-dp(55)?1:0;
    if(direction!=0&&canScrollList(direction)){
     scrollListBy(direction*dp(9));updateRange();postOnAnimation(this);
    }
   }
  };
  void endDrag(boolean cancel){
   removeCallbacks(edge);
   if(anchor<0)return;
   anchor=last=-1;
   selection.finishRange(cancel);
   if(getParent()!=null)getParent().requestDisallowInterceptTouchEvent(false);
   if(selection.active&&cancel)refreshSelection();
  }
  void cancelChild(MotionEvent e){
   MotionEvent cancel=MotionEvent.obtain(e);cancel.setAction(MotionEvent.ACTION_CANCEL);
   super.dispatchTouchEvent(cancel);cancel.recycle();
  }
  int initialCols,focusIndex=-1,focusY;
  float focusX,zoomFactor=1;
  boolean blocked;
  android.animation.ValueAnimator settle;
  final Paint spot=new Paint(Paint.ANTI_ALIAS_FLAG);
  final RectF rim=new RectF();
  int signal=-1;
  long signalTime;
  void hint(int pos){
   if(!motionEnabled())return;
   signal=pos;signalTime=SystemClock.uptimeMillis();postInvalidateOnAnimation();
  }
  void settleZoom(){
   if(settle!=null)settle.cancel();
   if(zoomFactor==1)return;
   if(!motionEnabled()){resetZoom();return;}
   settle=android.animation.ValueAnimator.ofFloat(zoomFactor,1f);
   settle.setDuration(155);
   settle.setInterpolator(EASE);
   settle.addUpdateListener(a->{zoomFactor=(float)a.getAnimatedValue();invalidate();});
   settle.start();
  }
  void resetZoom(){
   if(settle!=null)settle.cancel();
   zoomFactor=1;signal=-1;invalidate();
  }
  void finishPinch(){
   if(!pinching||blocked)return;
   blocked=true;
   if(initialCols!=cols){
    vault.pref.edit().putInt(columnKey(),cols).apply();
    if(!opened)hint(focusIndex);
   }
   settleZoom();
  }
  int nearest(float x,float y){
   int at=hit(x,y);if(at>=0)return at;
   int pos=pointToPosition((int)x,(int)y);
   if(pos<0)pos=y>getHeight()/2?getLastVisiblePosition():getFirstVisiblePosition();
   if(pos>=0&&pos<adapter.rows.size()){
    GridAdapter.DayRow r=adapter.rows.get(pos);
    View line=getChildAt(pos-getFirstVisiblePosition());
    if(!r.heading&&line instanceof ViewGroup){
     ViewGroup group=(ViewGroup)line;
     float best=Float.MAX_VALUE;int result=r.start;
     for(int i=0;i<group.getChildCount()&&r.start+i<r.end;i++){
      View tile=group.getChildAt(i);
      float dx=x-line.getLeft()-(tile.getLeft()+tile.getRight())*.5f;
      float dy=y-line.getTop()-(tile.getTop()+tile.getBottom())*.5f;
      if(dx*dx+dy*dy<best){best=dx*dx+dy*dy;result=r.start+i;}
     }
     return result;
    }
   }
   return adapter.photoAt(pos);
  }
  void pinch(MotionEvent e){
   int action=e.getActionMasked();
   float span=(float)Math.hypot(e.getX(0)-e.getX(1),e.getY(0)-e.getY(1));
   float x=(e.getX(0)+e.getX(1))*.5f,y=(e.getY(0)+e.getY(1))*.5f;
   if(!pinching){
    endDrag(true);cancelChild(e);resetZoom();
    pinching=true;initialCols=cols;startSpan=Math.max(dp(12),span);
    focusX=x;focusY=(int)y;focusIndex=nearest(x,y);
    int first=hit(e.getX(0),e.getY(0));
    if(!selection.active&&!GridScale.compact(cols)&&first>=0&&first==hit(e.getX(1),e.getY(1)))spread=first;
   }
   if(e.getPointerCount()!=2||action==MotionEvent.ACTION_POINTER_UP||action==MotionEvent.ACTION_CANCEL){
    finishPinch();return;
   }
   if(blocked||action!=MotionEvent.ACTION_MOVE||shown.isEmpty())return;
   if(spread>=0&&span>startSpan){
    if(span-startSpan>dp(34)&&spread<shown.size()&&!selection.active){
     opened=true;finishPinch();show(spread);
    }
    return;
   }
   if(Math.abs(span-startSpan)<dp(6)&&cols==initialCols){
    zoomFactor=1;invalidate();return;
   }
   spread=-1;
   int count=GridScale.choose(initialCols,cols,startSpan,Math.max(dp(8),span));
   focusY=(int)y;focusX=x;
   if(count!=cols)resizeGrid(count,focusIndex,focusY);
   zoomFactor=PhotoMotion.clamp((span/startSpan)*cols/initialCols,.88f,1.14f);
   invalidate();
  }
  @Override protected boolean drawChild(Canvas c,View child,long time){
   // The pinned copy owns the text. Keep the photos underneath it.
   if(child==pinnedSource&&pinned.getVisibility()==VISIBLE)return false;
   return super.drawChild(c,child,time);
  }
  @Override protected void dispatchDraw(Canvas canvas){
   int save=canvas.save();
   int top=photoEdge();
   if(top>0)canvas.clipRect(0,getScrollY()+top,getWidth(),getScrollY()+getHeight());
   if(zoomFactor!=1)canvas.scale(zoomFactor,zoomFactor,focusX,focusY);
   super.dispatchDraw(canvas);
   long elapsed=SystemClock.uptimeMillis()-signalTime;
   if(signal>=0&&elapsed<700&&signal<shown.size()){
    int row=adapter.rowAt(signal);
    if(row<adapter.rows.size()&&adapter.rows.get(row).heading)row++;
    View v=getChildAt(row-getFirstVisiblePosition());
    if(v instanceof LinearLayout&&row<adapter.rows.size()){
     LinearLayout parent=(LinearLayout)v;
     int index=signal-adapter.rows.get(row).start;
     if(index>=0&&index<parent.getChildCount()){
      View tile=parent.getChildAt(index);
      if(tile.getTag()==shown.get(signal)){
       // Follow the actual cell transform, including the selection inset.
       rim.set(0,0,tile.getWidth(),tile.getHeight());
       if(tile instanceof MiniTile){
        float inset=(1f-((MiniTile)tile).inset)*.5f;
        rim.inset(tile.getWidth()*inset,tile.getHeight()*inset);
       }
       tile.getMatrix().mapRect(rim);
       rim.offset(tile.getLeft(),tile.getTop());
       parent.getMatrix().mapRect(rim);
       rim.offset(parent.getLeft(),parent.getTop());
       float half=Math.min(dp(1),Math.min(rim.width(),rim.height())*.2f);
       rim.inset(half,half);
       spot.setStyle(Paint.Style.STROKE);
       spot.setStrokeJoin(tile instanceof MiniTile?Paint.Join.MITER:Paint.Join.ROUND);
       spot.setColor(green);spot.setAlpha((int)(255*Math.min(1,(700-elapsed)/360f)));
       spot.setStrokeWidth(2*half);canvas.drawRect(rim,spot);
      }
     }
    }
    postInvalidateOnAnimation();
   }
   canvas.restoreToCount(save);
  }
  PinchGrid(){super(Main.this);}
  public boolean dispatchTouchEvent(MotionEvent event){
   if(movement.touch(this,event))return true;
   int action=event.getActionMasked();
   if(action==MotionEvent.ACTION_DOWN){
    pinching=opened=blocked=false;spread=-1;resetZoom();
   }
   if(opened)return true;
   if(event.getPointerCount()>=2){pinch(event);return true;}
   if(pinching){finishPinch();return true;}
   if(action==MotionEvent.ACTION_DOWN){
    // Selection chrome can move the grid under a stationary finger.
    rawStartX=event.getRawX();rawStartY=event.getRawY();down=hit(event.getX(),event.getY());
   }
   if(action==MotionEvent.ACTION_MOVE){
    float dx=Math.abs(event.getRawX()-rawStartX),dy=Math.abs(event.getRawY()-rawStartY);
    if(anchor<0&&selection.active&&down>=0){
     if(dx>dp(9)&&dx>dy*1.3f){cancelChild(event);beginDrag(down);}
     else if(dy>dp(8))down=-1;
    }
    if(anchor>=0){
     if(!moved&&Math.max(dx,dy)>dragSlop){moved=true;cancelChild(event);}
     if(moved){dragX=event.getX();dragY=event.getY();updateRange();removeCallbacks(edge);postOnAnimation(edge);}
     return true;
    }
   }
   if(anchor>=0&&(action==MotionEvent.ACTION_UP||action==MotionEvent.ACTION_CANCEL)){
    if(!moved)cancelChild(event);
    endDrag(action==MotionEvent.ACTION_CANCEL);return true;
   }
   // Keep a first finger that lands in the space between tiles.
   return super.dispatchTouchEvent(event)||action==MotionEvent.ACTION_DOWN;
  }
 }
 int gap(int count){return Math.max(1,dp(1));}
 int cellSize(int n){
  int w=grid.getWidth()>0?grid.getWidth():getResources().getDisplayMetrics().widthPixels;
  return GridScale.cell(w-grid.getPaddingLeft()-grid.getPaddingRight(),gap(n),n);
 }
 String layoutKey(){
  if(tab==1||tab==4&&resultTitle.startsWith("相册 · "))return "albumLayout";
  return tab==0||tab==ON_DAY?"timelineLayout":null;
 }
 int chosenLayout(){
  String key=layoutKey();
  int value=key==null?Mosaic.GRID:vault.pref.getInt(key,Mosaic.GRID);
  return value>=0&&value<Mosaic.LABELS.length?value:Mosaic.GRID;
 }
 void changeLayout(int style){
  String key=layoutKey();
  if(key==null||style<0||style>=Mosaic.LABELS.length||chosenLayout()==style&&!GridScale.compact(cols))return;
  PinchGrid g=(PinchGrid)grid;
  int y=g.getHeight()/2,index=g.nearest(g.getWidth()*.5f,y);
  boolean first=g.getFirstVisiblePosition()==0&&(g.getChildCount()==0||g.getChildAt(0).getTop()>=0);
  if(!GridScale.compact(cols))Motion.reflow(grid);
  vault.pref.edit().putInt(key,style).apply();
  if(GridScale.compact(cols)){
   if(style!=Mosaic.GRID)resizeGrid(5,index,y);
   return;
  }
  g.resetZoom();
  adapter.rebuild();adapter.notifyDataSetChanged();
  if(first){
   g.setSelectionFromTop(0,0);
  }
  else if(!shown.isEmpty())positionTile(index,y);

 }
 // A recycled row number alone is ambiguous after a density or metadata change.
 static final class GridAnchor{
  final String id;
  final int y,width,cols,style,index;
  GridAnchor(String id,int y,int width,int cols,int style,int index){
   this.id=id;this.y=y;this.width=width;this.cols=cols;this.style=style;this.index=index;
  }
 }
 GridAnchor gridAnchor(){
  if(grid.getChildCount()==0||shown.isEmpty()||grid.getFirstVisiblePosition()==0&&grid.getChildAt(0).getTop()>=0)return null;
  int y=grid.getHeight()/2;
  int i=((PinchGrid)grid).nearest(grid.getWidth()*.5f,y);
  if(i<0||i>=shown.size())return null;
  int row=adapter.photoRow(i);
  View line=grid.getChildAt(row-grid.getFirstVisiblePosition());
  if(line instanceof ViewGroup){
   View tile=((ViewGroup)line).getChildAt(i-adapter.rows.get(row).start);
   if(tile!=null)y=line.getTop()+tile.getTop()+tile.getHeight()/2;
  }
  return new GridAnchor(shown.get(i).id,y,grid.getWidth(),cols,adapter.style,i);
 }
 void restoreAnchor(GridAnchor anchor,boolean reloaded){
  // Keep the exact row offset supplied by HomeDeck when geometry hasn't changed.
  if(anchor==null)return;
  if(grid.getHeight()==0){
   List<Vault.Item> source=shown;
   grid.post(()->{if(source==shown&&grid.getHeight()>0)restoreAnchor(anchor,reloaded);});
   return;
  }
  if(!reloaded&&anchor.width==grid.getWidth()&&anchor.cols==cols&&anchor.style==adapter.style
    &&anchor.index<shown.size()&&anchor.id.equals(shown.get(anchor.index).id))return;
  for(int i=0;i<shown.size();i++)if(anchor.id.equals(shown.get(i).id)){
   positionTile(i,anchor.width==grid.getWidth()?anchor.y:grid.getHeight()/2);return;
  }
 }
 void reloadPreviews(){
  GridAnchor anchor=gridAnchor();
  clearPreviews();filter();restoreAnchor(anchor,true);
 }
 void positionTile(int index,int y){
  if(index<0||index>=shown.size())return;
  int row=adapter.photoRow(index);
  android.graphics.Rect bounds=adapter.tileBounds(row,index);
  int lo=grid.getPaddingTop()+(tab==4?0:dp(44)),hi=grid.getHeight()-grid.getPaddingBottom();
  int size=bounds.height();
  int top=Math.max(lo,Math.min(y-size/2,hi-size));
  grid.setSelectionFromTop(row,top-bounds.top-grid.getPaddingTop());
 }
 void changeColumns(int count,int anchor){
  PinchGrid g=(PinchGrid)grid;
  int y=g.getHeight()/2;
  int index=y>0?g.nearest(g.getWidth()*.5f,y):adapter.photoAt(anchor);
  if(cols==count)return;
  g.resetZoom();resizeGrid(count,index,y);g.hint(index);
 }
 void resizeGrid(int count,int pos,int y){
  if(GridScale.restore(count)!=count||count==cols)return;
  if(!((PinchGrid)grid).pinching&&!GridScale.compact(cols)&&!GridScale.compact(count))Motion.reflow(grid);
  int previous=cols;cols=count;
  PinchGrid g=(PinchGrid)grid;
  if(!g.pinching||g.blocked)vault.pref.edit().putInt(columnKey(),cols).apply();
  colButton.setText(cols+" 列");
  colButton.setContentDescription(GridScale.title(cols)+"，调整网格");
  grid.setPadding(0,selection.active||compactSearch?0:dp(34),0,dp(2)+dockInset);
  adapter.rebuild();adapter.notifyDataSetChanged();
  if(!shown.isEmpty()){
   if(y>=0)positionTile(pos,y);
   else grid.setSelectionFromTop(pos==0?0:adapter.rowAt(pos),0);
   if(!g.pinching&&motionEnabled()&&g.getHeight()>0&&y>=0){
    g.focusX=g.getWidth()*.5f;g.focusY=y;
    g.zoomFactor=previous>count?.96f:1.05f;
    g.settleZoom();
   }
  }
 }
 void toggleFit(){
  fitTiles=!fitTiles;vault.pref.edit().putBoolean("fitTiles",fitTiles).apply();
  int first=grid.getFirstVisiblePosition();
  int top=grid.getChildCount()==0?0:grid.getChildAt(0).getTop()-grid.getPaddingTop();
  adapter.notifyDataSetChanged();
  if(!shown.isEmpty())grid.setSelectionFromTop(first,top);
  Motion.fitGrid(grid,fitTiles,green);
  toast(fitTiles?"按原比例显示完整照片":"缩略图填满画框");
 }
 // Use the same column list for touch, keyboard and accessibility navigation.
 // A single accessible list item paints all three labels. Measuring a list
 // of grid choices should not require three TextViews per choice.
 class GridOption extends View {
  final Paint paint=new Paint(Paint.ANTI_ALIAS_FLAG);
  final Paint number=new Paint(Paint.ANTI_ALIAS_FLAG),period=new Paint(Paint.ANTI_ALIAS_FLAG);
  int columns;String title,grouping;
  boolean active;
  GridOption(){
   super(Main.this);
   float unit=getResources().getDisplayMetrics().scaledDensity;
   number.setTextSize(16*unit);number.setTypeface(Typeface.DEFAULT_BOLD);
   period.setTextSize(13*unit);
  }
  void bind(int n){
   columns=n;active=n==cols;title=n+" 列";
   String scale=tab==4?"":n>=16?"年":n>=8?"月":"日";
   grouping=scale.isEmpty()?"":"按"+scale+"分组";
   number.setColor(active?green:fg);period.setColor(muted);
   setBackgroundColor(active?pale:Color.TRANSPARENT);
   setContentDescription(title+(scale.isEmpty()?"":"，"+grouping)+(active?"，已选":""));
   setSelected(active);invalidate();
  }
  boolean stacked(int width){
   return !grouping.isEmpty()&&number.measureText(title)+period.measureText(grouping)+dp(114)>width;
  }
  @Override protected void onMeasure(int w,int h){
   int width=MeasureSpec.getSize(w);
   float lines=number.getFontSpacing()+(stacked(width)?period.getFontSpacing():0);
   setMeasuredDimension(width,resolveSize(Math.max(dp(48),Math.round(lines)+dp(10)),h));
  }
  @Override protected void onDraw(Canvas c){
   super.onDraw(c);
   paint.setColor(active?green:muted);
   int n=Math.min(columns,8);
   float span=dp(23),pitch=span/n,size=pitch*(n<=3?.83f:.71f),r=size*.18f;
   float start=dp(28)-span/2f+(pitch-size)/2f,y=(getHeight()-span+pitch-size)/2f;
   for(int j=0;j<n;j++,y+=pitch){
    float x=start;
    for(int i=0;i<n;i++,x+=pitch)c.drawRoundRect(x,y,x+size,y+size,r,r,paint);
   }
   float center=getHeight()/2f;
   boolean stack=stacked(getWidth());
   c.drawText(title,dp(56),center-(number.ascent()+number.descent()+(stack?period.getFontSpacing():0))/2f,number);
   c.drawText(grouping,stack?dp(56):getWidth()-dp(50)-period.measureText(grouping),
      center+(stack?number.getFontSpacing()/2:0)-(period.ascent()+period.descent())/2f,period);

  }
 }

 // Shape applies to the outline of each date group. Neither tile sizing
 // nor scroll anchors depend on this choice.
 void setGroupShape(boolean round){
  if(roundGroups==round)return;
  roundGroups=round;
  vault.pref.edit().putBoolean("roundGroups",round).apply();
  int start=grid.getFirstVisiblePosition();
  for(int i=0;i<grid.getChildCount()&&start+i<adapter.rows.size();i++){
   View row=grid.getChildAt(i);
   if(row instanceof LinearLayout&&!adapter.rows.get(start+i).heading)
    adapter.groupCorners((LinearLayout)row,start+i);
  }
  grid.invalidate();
 }
 final class ShapeChoice extends TextView{
  final boolean round;
  final Paint pen=new Paint(Paint.ANTI_ALIAS_FLAG);
  ShapeChoice(boolean rounded){
   super(Main.this);round=rounded;
   setText(round?"圆角":"直角");setTextSize(15);setGravity(Gravity.CENTER);
   setSingleLine(true);setPadding(dp(25),0,0,0);
   setContentDescription(round?"照片分组圆角":"照片分组直角");
   pen.setStyle(Paint.Style.STROKE);pen.setStrokeWidth(1.5f*getResources().getDisplayMetrics().density);
   setOnClickListener(v->{
    setGroupShape(round);
    ViewGroup bar=(ViewGroup)getParent();
    for(int i=0;i<bar.getChildCount();i++)((ShapeChoice)bar.getChildAt(i)).update();
   });
   update();
  }
  void update(){
   boolean active=round==roundGroups;
   setSelected(active);int ink=active?(aurora?white:accentInk):fg;
   setTextColor(ink);pen.setColor(ink);
   setBackground(active?(aurora?Aurora.button(dp(12)):touchSurface(green,12)):touchSurface(Color.TRANSPARENT,12));
   invalidate();
  }
  @Override protected void onDraw(Canvas c){
   super.onDraw(c);
   float x=getCompoundPaddingLeft()+getLayout().getLineLeft(0)-dp(17),y=getHeight()/2f;
   float h=dp(7),r=round?dp(5):0;
   c.drawRoundRect(x-h,y-h,x+h,y+h,r,r,pen);
  }
 }
 LinearLayout shapePicker(){
  LinearLayout bar=row(false);bar.setBackground(fill(pale,15));pad(bar,3,3);
  for(boolean round:new boolean[]{true,false})add(bar,new ShapeChoice(round),0,lineHeight(44,15,10),1,0);
  return bar;
 }
 void columnPicker(){
  if(activeCard!=null)return;
  int key=(tab==0?1024:0)+cols*32+(tab==4?2:0)+(fitTiles?1:0)+(layoutKey()!=null?4:0)+chosenLayout()*8;
  if(gridChoices!=null&&gridChoiceKey==key){gridChoices.show();return;}
  LinearLayout options=row(true);
  LinearLayout title=row(true);pad(title,16,12);
  add(title,text("照片布局",20,fg,true),-1,lineHeight(38,20,4),0,0);
  options.addView(privacySwitch());
  LinearLayout scales=row(false);title.addView(scales);
  PromptCard dlg=new PromptCard(this,"照片布局",title,options,fitTiles?"填满画框":"显示完整照片",
   ()->{activeCard.dismiss();toggleFit();},"完成",null,null);
  if(layoutKey()!=null){
   int perRow=getResources().getConfiguration().screenWidthDp>=480?4:2;
   for(int base=0;base<Mosaic.LABELS.length;base+=perRow){
    LinearLayout modes=row(false);title.addView(modes);
    for(int i=base;i<base+perRow;i++){
     final int choice=i;
     boolean active=choice==chosenLayout();
     TextView chip=button(Mosaic.LABELS[i],active,()->{
      dlg.dismiss();changeLayout(choice);
     });
     chip.setSelected(active);pad(chip,3,3);add(modes,chip,0,lineHeight(44,15,10),1,3);
    }
   }
  }
  if(tab==0)add(title,shapePicker(),-1,-2,0,3);
  for(int n:GridScale.STEPS){
   if(options.getChildCount()>0)Prompt.groupGap(this,options);
   GridOption option=new GridOption();option.bind(n);
   option.setFocusable(true);
   option.setForeground(new RippleDrawable(android.content.res.ColorStateList.valueOf((green&0xffffff)|0x24000000),null,fill(white,12)));
   option.setOnClickListener(v->{changeColumns(n,grid.getFirstVisiblePosition());dlg.dismiss();});
   options.addView(option,-1,-2);
   if(n==cols)dlg.reveal=option;
  }
  if(tab==4)scales.setVisibility(View.GONE);
  int[] levels={20,10,5};
  for(int n:levels){
   boolean active=GridScale.precision(n)==GridScale.precision(cols);
   TextView chip=button(n==20?"年":n==10?"月":"日",active,()->{
    changeColumns(n,grid.getFirstVisiblePosition());dlg.dismiss();
   });
   chip.setSelected(active);pad(chip,4,4);add(scales,chip,0,lineHeight(44,15,10),1,3);
  }
  gridChoices=dlg;gridChoiceKey=key;
  dlg.show();
 }
 String periodLabel(String key){
  if(key.length()==4)return key+"年";
  if(key.length()==7)return key.substring(0,4)+"年"+(key.charAt(5)=='0'?key.substring(6):key.substring(5))+"月";
  return dayLabel(key);
 }
 Map<String,String> named=new HashMap<>();
 volatile List<Person> people=new ArrayList<>();
 Map<String,Integer> results=new HashMap<>();
 String resultTitle="";
 static class Person{
  String name,cover;List<String> ids=new ArrayList<>();double x,y,w,h;
  Person(JSONObject o)throws Exception{
   name=o.getString("name");cover=o.getString("cover");
   JSONArray a=o.getJSONArray("ids");for(int j=0;j<a.length();j++)ids.add(a.getString(j));
   JSONArray b=o.getJSONArray("box");x=b.getDouble(0);y=b.getDouble(1);w=b.getDouble(2);h=b.getDouble(3);
  }
 }
 void loadPeople(byte[] data)throws Exception{
  List<Person> all=new ArrayList<>();Map<String,String> names=new HashMap<>();
  JSONArray a=new JSONArray(new String(data,"UTF-8"));
  for(int i=0;i<a.length();i++){
   Person p=new Person(a.getJSONObject(i));all.add(p);
   if(!p.name.isEmpty())for(String id:p.ids)names.put(id,names.getOrDefault(id,"")+" "+p.name);
  }
  ui(()->{people=all;named=names;deck.invalidatePage(2);});
 }
 AssistantDock assistantDock;
 int dockInset;
 boolean featuredGrid,photoHeader;
 int headerIndex=-1;
 static final int HEADER_FADE_DP=12;
 // The background and the scrolling date must meet on the same colour.
 int daylightEdge(){return aurora?0xffeff1fe:frost?0xffe9eff2:0xfff2f7f4;}
 // A compact two-photo backdrop is independent of the scrolling list.
 // Only reuse in-memory thumbnails. Never request originals or unmask IDs.
 final class HeaderPhotos extends Drawable{
  final Paint paint=new Paint(Paint.FILTER_BITMAP_FLAG);
  final Rect src=new Rect(),dst=new Rect();
  // One small cached layer. The title side stays bright, colour collects behind
  // the controls. Crop to the middle of the photo rather than squeezing it.
  final Bitmap wash=night?null:Bitmap.createBitmap(12,6,Bitmap.Config.ARGB_8888);
  final Canvas sampler=night?null:new Canvas(wash);
  final Paint mask=night?null:new Paint();
  final GradientDrawable haze=night?null:new GradientDrawable(GradientDrawable.Orientation.TL_BR,
    aurora?new int[]{0xffe9efff,0xffdde2fc,0xffe6dffe}:
    frost?new int[]{0xfff6f5f3,0xffd5e4ef}:new int[]{0xfffafbf9,0xffe0eee9});
  int sampled;
  final GradientDrawable daylight=night?null:new GradientDrawable(GradientDrawable.Orientation.TOP_BOTTOM,
   new int[]{bg,(bg&0xffffff)|0x55000000,bg&0xffffff,(daylightEdge()&0xffffff)|0x33000000,
    (daylightEdge()&0xffffff)|0x92000000,(daylightEdge()&0xffffff)|0xe0000000,daylightEdge()});
  HeaderPhotos(){
   if(night)return;
   // Apply the horizontal mask once per safe thumbnail, never to a screen-sized layer.
   mask.setShader(new LinearGradient(wash.getWidth()*.15f,0,wash.getWidth()*.83f,0,
    0x00ffffff,0x38ffffff,Shader.TileMode.CLAMP));
   mask.setXfermode(new PorterDuffXfermode(PorterDuff.Mode.DST_IN));
  }
  final GradientDrawable shade=new GradientDrawable(GradientDrawable.Orientation.TOP_BOTTOM,
   new int[]{0x99070f19,0x80081116,0xaa071014,0xc0071014});
  final GradientDrawable fade=new GradientDrawable(GradientDrawable.Orientation.TOP_BOTTOM,
   new int[]{bg&0xffffff,(bg&0xffffff)|0x3c000000,(bg&0xffffff)|0xc3000000,bg});
  final GradientDrawable tail=new GradientDrawable(GradientDrawable.Orientation.TOP_BOTTOM,
   new int[]{night?bg:daylightEdge(),(night?bg:daylightEdge())&0xffffff});
  void tile(Canvas canvas,int index,int left,int right,int h){
   if(index<0||index>=shown.size()||left>=right||h<1)return;
   Vault.Item item=shown.get(index);
   if(shielded(item))return;
   Bitmap image=cache.get(item.key());if(image==null)image=fallback(item.key());
   if(image==null||image.isRecycled())return;
   int w=right-left,bw=image.getWidth(),bh=image.getHeight();
   float ratio=Math.max(w/(float)bw,h/(float)bh);
   int x=Math.max(0,(bw-Math.round(w/ratio))/2),y=Math.max(0,(bh-Math.round(h/ratio))/2);
   src.set(x,y,bw-x,bh-y);dst.set(left,0,right,h);
   canvas.drawBitmap(image,src,dst,paint);
  }
  @Override public void draw(Canvas canvas){
   if(!photoHeader||tab!=0)return;
   int edge=head.getHeight()+strip.getHeight(),w=getBounds().width();
   if(edge<=0||w<=0)return;
   // One continuous backdrop behind the title. Dissolve into the
   // theme at the first day instead of painting a second band over the date.
   int h=edge+dp(HEADER_FADE_DP);
   if(!night){
    drawDaylight(canvas,dayPreview(),w,h);
    return;
   }
   int a=-1,b=-1;
   for(int i=Math.max(0,headerIndex),end=Math.min(shown.size(),i+8);i<end;i++){
    Vault.Item item=shown.get(i);
    if(shielded(item)||cache.get(item.key())==null&&fallback(item.key())==null)continue;
    if(a==-1)a=i;else{b=i;break;}
   }
   paint.setColor(0xff263845);canvas.drawRect(0,0,w,h,paint);
   int split=b<0?w:(2*w)/3;
   tile(canvas,a,0,split,h);tile(canvas,b,split+dp(2),w,h);
   shade.setBounds(0,0,w,h);shade.draw(canvas);
   fade.setBounds(0,edge-dp(night?22:9),w,h);fade.draw(canvas);
   tail.setBounds(0,h,w,h+dp(34));tail.draw(canvas);
  }
  Bitmap dayPreview(){
   int start=Math.max(0,headerIndex);
   if(start>=shown.size()||adapter.rows.isEmpty())return null;
   int row=adapter.rowAt(start);
   if(row>=adapter.rows.size())return null;
   int end=Math.min(shown.size(),Math.min(start+8,adapter.rows.get(row).end));
   for(int i=start;i<end;i++){
    Vault.Item item=shown.get(i);
    if(shielded(item))continue;
    String key=item.key();
    Bitmap image=cache.get(key);
    if(image==null)image=fallback(key);
    if(image!=null&&!image.isRecycled()&&image.getConfig()!=Bitmap.Config.HARDWARE)return image;
   }
   return null;
  }
  void drawDaylight(Canvas c,Bitmap image,int w,int h){
   int id=image==null?0:image.getGenerationId();
   if(id!=0&&id!=sampled){
    wash.eraseColor(Color.TRANSPARENT);
    int iw=image.getWidth(),ih=image.getHeight();
    int sw=Math.min(iw,Math.max(1,ih*2)),sh=Math.min(ih,Math.max(1,iw/2));
    int x=(iw-sw)/2,y=Math.round((ih-sh)*.46f);
    src.set(x,y,x+sw,y+sh);
    dst.set(0,0,wash.getWidth(),wash.getHeight());
    sampler.drawBitmap(image,src,dst,paint);
    sampler.drawRect(dst,mask);
   }
   sampled=id;
   dst.set(0,0,w,h);
   haze.setBounds(dst);haze.draw(c);
   if(id!=0)c.drawBitmap(wash,null,dst,paint);
   // Meet the sticky date at exactly its first colour. Leave the page visible below.
   daylight.setBounds(dst);daylight.draw(c);
   tail.setBounds(0,h,w,h+dp(32));tail.draw(c);
  }
  public int getOpacity(){return PixelFormat.TRANSLUCENT;}
  public void setAlpha(int alpha){}
  public void setColorFilter(ColorFilter filter){}
 }
 void updateCover(boolean enabled,boolean joined){
  if(enabled==photoHeader&&joined==featuredGrid)return;
  int anchor=adapter.photoAt(grid.getFirstVisiblePosition());
  featuredGrid=joined;photoHeader=enabled;headerIndex=-1;
  deck.timeline.setBackground(enabled?new HeaderPhotos():null);
  coverSearch.setVisibility(enabled?View.VISIBLE:View.GONE);
  coverFilter.setVisibility(enabled?View.VISIBLE:View.GONE);
  findButton.setVisibility(enabled?View.GONE:View.VISIBLE);
  colButton.setVisibility(enabled?View.GONE:View.VISIBLE);
  if(tab==0)extra.setVisibility(enabled?View.GONE:View.VISIBLE);
  heading.setTextSize(headerSize());
  group.setVisibility(enabled?View.GONE:View.VISIBLE);
  pad(group,0,6);
  head.setPadding(dp(16),dp(enabled?10:8),dp(16),dp(enabled?6:0));
  boolean darkCover=enabled&&night;
  heading.setTextColor(darkCover?white:fg);group.setTextColor(muted);
  head.setBackground(enabled?null:aurora?light:null);
  extra.setTextColor(fg);colButton.setTextColor(fg);
  if(find.getVisibility()==View.VISIBLE)searchStyle(true);
  if(tab==0)group.setText(shown.size()+" 项");
  pinnedIndex=-1;
  adapter.rebuild();adapter.notifyDataSetChanged();
  if(anchor>0&&anchor<shown.size())grid.setSelectionFromTop(adapter.photoRow(anchor),0);
 }

 // Keep the bottom controls outside the page gesture handler. Only the controls intercept taps.
 final class FloatHost extends FrameLayout{
  FloatHost(){super(Main.this);}
  private ScrollView dockScroll;
  private float dockX,dockY;
  private boolean forwarding;
  private void relay(MotionEvent e,int action,float x,float y){
   MotionEvent copy=MotionEvent.obtain(e);
   copy.setAction(action);
   copy.setLocation(x,y);
   offsetRect.set((int)x,(int)y,(int)x+1,(int)y+1);
   offsetRectIntoDescendantCoords(dockScroll,offsetRect);
   copy.setLocation(offsetRect.left,offsetRect.top-dockScroll.getScrollY()-Math.max(0,dockY-dockScroll.getHeight()+1));
   dockScroll.dispatchTouchEvent(copy);copy.recycle();
  }
  private final Rect offsetRect=new Rect();
  @Override public boolean dispatchTouchEvent(MotionEvent event){
   int action=event.getActionMasked();
   if(action==MotionEvent.ACTION_DOWN){
    forwarding=false;dockScroll=null;dockX=event.getX();dockY=event.getY();
    if(deck.current()==4&&guide==null&&filters.isShown()&&deck.pages[4] instanceof ScrollView){
     filters.getHitRect(offsetRect);
     if(offsetRect.contains((int)dockX,(int)dockY))dockScroll=(ScrollView)deck.pages[4];
    }
   }
   if(dockScroll!=null){
    if(!forwarding&&event.getPointerCount()>1)dockScroll=null;
    else if(!forwarding&&action==MotionEvent.ACTION_MOVE){
     float dx=Math.abs(event.getX()-dockX),dy=Math.abs(event.getY()-dockY);
     if(dx>dp(8)&&dx>=dy)dockScroll=null;
     else if(dy>ViewConfiguration.get(Main.this).getScaledTouchSlop()&&dy>dx){
      MotionEvent cancel=MotionEvent.obtain(event);cancel.setAction(MotionEvent.ACTION_CANCEL);
      super.dispatchTouchEvent(cancel);cancel.recycle();
      forwarding=true;relay(event,MotionEvent.ACTION_DOWN,dockX,dockY);
     }
    }
    if(forwarding){
     relay(event,action,event.getX(),event.getY());
     if(action==MotionEvent.ACTION_UP||action==MotionEvent.ACTION_CANCEL){dockScroll=null;forwarding=false;}
     return true;
    }
    if(action==MotionEvent.ACTION_UP||action==MotionEvent.ACTION_CANCEL)dockScroll=null;
   }
   return super.dispatchTouchEvent(event);
  }
  @Override protected void onMeasure(int w,int h){
   assistantDock.sync();
   dockInset=0;
   int width=MeasureSpec.getSize(w),height=MeasureSpec.getSize(h);
   boolean low=width>height&&height<dp(260);
   boolean hideNav=low&&!assistantDock.resizing();
   assistantDock.getLayoutParams().height=dp(low&&height<dp(150)?16:compactWindow(width,height)?26:36);
   // IMEs on short screens can leave only 110 dp. Keep the search field and
   // results together, then restore both bars when the keyboard goes away.
   boolean typing=low&&!selection.active&&find.getVisibility()==VISIBLE;
   if(compactSearch!=typing){
    compactSearch=typing;
    head.getLayoutParams().height=typing?0:-2;
    strip.getLayoutParams().height=typing?0:-2;
    pinnedIndex=-1;
   }
   if(filters!=null){
    FrameLayout.LayoutParams nav=(FrameLayout.LayoutParams)filters.getLayoutParams();
    nav.gravity=Gravity.BOTTOM|Gravity.CENTER_HORIZONTAL;
    nav.width=width>dp(620)?dp(592):-1;
    // During adjustResize the keyboard can leave less than two rows of content.
    nav.height=hideNav?0:-2;
    nav.bottomMargin=dp(shortWide()?5:12);
   }
   if(filters!=null&&!hideNav&&filters.getVisibility()==VISIBLE){
    measureChildWithMargins(filters,w,0,h,0);
    dockInset=filters.getMeasuredHeight()+dp(shortWide()?9:18);
   }
   if(selectionBottom!=null&&selectionBottom.getVisibility()==VISIBLE){
    FrameLayout.LayoutParams pick=(FrameLayout.LayoutParams)selectionBottom.getLayoutParams();
    pick.gravity=Gravity.BOTTOM|Gravity.CENTER_HORIZONTAL;
    pick.width=width>dp(548)?dp(528):-1;
    pick.bottomMargin=dp(shortWide()?5:10);
    measureChildWithMargins(selectionBottom,w,0,h,0);
    dockInset=selectionBottom.getMeasuredHeight()+dp(18);
   }
   if(progress!=null){
    FrameLayout.LayoutParams lp=(FrameLayout.LayoutParams)progress.getLayoutParams();
    lp.bottomMargin=dockInset+dp(6);
    if(progress.getVisibility()==VISIBLE){
     int limit=Math.min(dp(340),Math.max(dp(100),MeasureSpec.getSize(w)-dp(32)));
     if(progress.getMaxWidth()!=limit)progress.setMaxWidth(limit);
     progress.measure(MeasureSpec.makeMeasureSpec(limit,MeasureSpec.AT_MOST),MeasureSpec.makeMeasureSpec(0,MeasureSpec.UNSPECIFIED));
     dockInset+=progress.getMeasuredHeight()+dp(12);
    }
   }
   if(months!=null){
    // The featured tile affects cell geometry only. Every density uses the same section headings.
    boolean floating=tab==0&&!selection.active&&head.getVisibility()==VISIBLE&&find.getVisibility()!=VISIBLE
      &&strip.getVisibility()==VISIBLE&&!shown.isEmpty()
      &&(getResources().getConfiguration().fontScale<=1.2f||width>=dp(480))
      &&width>=dp(340)&&(height>dp(480)||compactWindow(width,height)&&!low);
    boolean cover=floating&&height>dp(480)&&chosenLayout()==Mosaic.GRID&&cols==3&&MeasureSpec.getSize(w)/cols>=dp(112);
    // Inset the whole list, not individual cells. ListView hit testing, gesture
    // anchors and mosaic sizing then continue to use one local coordinate system.
    int inset=dayInset();
    FrameLayout.LayoutParams list=(FrameLayout.LayoutParams)grid.getLayoutParams();
    list.leftMargin=list.rightMargin=inset;
    updateCover(floating,cover);
    if(floating){
     boolean wide=compactWindow(width,height);
     head.setPadding(dp(16),dp(wide?5:10),dp(16),dp(wide?3:6));
    }
    int overlap=summaryInset();
    ((LinearLayout.LayoutParams)strip.getLayoutParams()).bottomMargin=-overlap;
    if(floating)syncHeaderPhotos();
    ((FrameLayout.LayoutParams)pinned.getLayoutParams()).topMargin=overlap;
    FrameLayout.LayoutParams rail=(FrameLayout.LayoutParams)months.getLayoutParams();
    rail.topMargin=overlap;rail.bottomMargin=dockInset;
   }
   super.onMeasure(w,h);
  }
 }
 // The fade and the scrolling photos share a single edge, independent of ListView padding.
 final class Mist extends Drawable{
  final GradientDrawable bottom,date,softDate;
  Mist(){
   int clear=bg&0xffffff;
   date=new GradientDrawable(GradientDrawable.Orientation.TOP_BOTTOM,
    new int[]{bg,clear|0xda000000,clear|0xc8000000,clear|0xb0000000,clear});
   softDate=night?null:new GradientDrawable(GradientDrawable.Orientation.TOP_BOTTOM,
    new int[]{daylightEdge(),clear|0xda000000,clear|0xc8000000,clear|0xb0000000,clear});
   bottom=new GradientDrawable(GradientDrawable.Orientation.BOTTOM_TOP,new int[]{clear|0xb0000000,clear|0x58000000,clear});
  }
  @Override public void draw(Canvas c){
   Rect b=getBounds();
   if(getCallback()==grid&&pinned!=null&&pinned.getVisibility()==View.VISIBLE){
    // Fade the departing text independently. Keep the edge covered until the
    // last photo leaves, shortening the gradient above the incoming date.
    int shift=Math.round(pinned.getTranslationY());
    int tail=Math.max(dp(6),dp(14)+shift);
    int top=photoEdge(),end=summaryInset()+pinned.getHeight()+shift+tail;
    if(end>top){
     GradientDrawable curtain=photoHeader&&softDate!=null?softDate:date;
     curtain.setBounds(b.left,b.top+top,b.right,b.top+end);
     curtain.draw(c);
    }
   }
   if(dockInset>0){
    bottom.setBounds(b.left,b.bottom-dockInset,b.right,b.bottom);bottom.draw(c);
   }
  }
  public void setAlpha(int a){}
  public void setColorFilter(ColorFilter f){}
  public int getOpacity(){return PixelFormat.TRANSLUCENT;}
 }
 final class DirectoryGrid extends GridView{
  final boolean faces;
  // This directory already owns the grouped lists used for search and covers.
  List<Vault.Item> source;
  Map<String,ArrayList<Vault.Item>> groups;
  final String pref;
  int columns,choice,limit;
  float span;
  int anchor,offset;
  boolean scaling,changed;
  TextView control;
  DirectoryGrid(boolean portraits){
   super(Main.this);faces=portraits;pref=faces?"peopleColumns":"albumColumns";
   choice=vault.pref.getInt(pref,0);
   setTag("directory");setVerticalScrollBarEnabled(false);setClipToPadding(false);
   setForeground(new Mist());
  }
  void attach(LinearLayout body){
   if(faces)control=directoryAction(body,"grid","人物排列",this::picker);
  }
  void picker(){
   if(limit<2)return;
   String[] labels=new String[limit];labels[0]="自动";
   for(int i=1;i<limit;i++)labels[i]=(i+1)+" 列";
   new Prompt(Main.this).setTitle(faces?"人物排列":"相册排列")
     .setSingleChoiceItems(labels,choice==0?0:columns-1,(d,i)->{
      capture(getWidth()/2f,getPaddingTop()+dp(10));resize(i==0?0:i+1);persist();d.dismiss();
     }).show();
  }
  int automatic(int width){
   int unit=faces?(getResources().getConfiguration().fontScale>1.2f?128:108):158;
   return Math.max(2,Math.min(limit,width/dp(unit)));
  }
  @Override protected void onMeasure(int width,int height){
   int w=MeasureSpec.getSize(width);
   limit=Math.max(2,Math.min(faces?8:6,(w+dp(6))/dp(faces?68:86)));
   int n=choice==0?automatic(w):Math.max(2,Math.min(limit,choice));
   if(columns!=n){
    columns=n;setNumColumns(n);
    if(control!=null){
     control.setContentDescription((faces?"人物":"相册")+"每行 "+n+" 个，点按选择或双指缩放");
    }
   }
   if(getPaddingBottom()!=dockInset||getPaddingTop()!=dp(8))setPadding(0,dp(8),0,dockInset);
   super.onMeasure(width,height);
  }
  void capture(float x,float y){
   anchor=pointToPosition((int)x,(int)y);
   if(anchor<0){
    anchor=getFirstVisiblePosition();
    for(int j=0;j<getChildCount();j++){
     View v=getChildAt(j);
     if(v.getTop()<=y&&v.getBottom()>=y){anchor+=j;break;}
    }
   }
   View v=getChildAt(anchor-getFirstVisiblePosition());
   offset=v==null?0:v.getTop()-getPaddingTop();
  }
  void resize(int n){
   choice=n;
   int count=n==0?automatic(getWidth()):n;
   if(count!=columns){
    // Invalidate recycled rows even if the data and window size did not change.
    ((BaseAdapter)getAdapter()).notifyDataSetChanged();
    setSelectionFromTop(anchor,offset);
    requestLayout();
   }
  }
  void persist(){vault.pref.edit().putInt(pref,choice).apply();}
  @Override public boolean dispatchTouchEvent(MotionEvent e){
   int action=e.getActionMasked();
   if(action==MotionEvent.ACTION_DOWN)scaling=false;
   if(!scaling&&e.getPointerCount()==2&&action==MotionEvent.ACTION_POINTER_DOWN){
    MotionEvent cancel=MotionEvent.obtain(e);cancel.setAction(MotionEvent.ACTION_CANCEL);
    super.dispatchTouchEvent(cancel);cancel.recycle();
    getParent().requestDisallowInterceptTouchEvent(true);
    capture((e.getX(0)+e.getX(1))/2,(e.getY(0)+e.getY(1))/2);
    span=distance(e);scaling=true;changed=false;
   }
   if(!scaling)return super.dispatchTouchEvent(e)||action==MotionEvent.ACTION_DOWN;
   if(action==MotionEvent.ACTION_MOVE&&e.getPointerCount()==2&&span>0){
    float now=distance(e),threshold=Math.max(dp(20),span*.19f);
    if(Math.abs(now-span)>=threshold){
     int n=Math.max(2,Math.min(limit,columns+(now<span?1:-1)));
     if(n!=columns){resize(n);changed=true;}
     span=now;
    }
   }
   if(action==MotionEvent.ACTION_POINTER_UP)span=0;
   if(action==MotionEvent.ACTION_UP||action==MotionEvent.ACTION_CANCEL){
    if(changed)persist();
    scaling=false;getParent().requestDisallowInterceptTouchEvent(false);
   }
   return true;
  }
  float distance(MotionEvent e){return (float)Math.hypot(e.getX(0)-e.getX(1),e.getY(0)-e.getY(1));}
 }
 // Reuse the same path for every draw, including software rendering.
 final class Cover extends Thumbnail{
  final boolean circle;
  Cover(boolean portrait){super(Main.this);circle=portrait;if(circle)setBackgroundColor(pale);}
  @Override protected void drawPhoto(Canvas c){
   // The album cover fills its outline. Keep the backing for missing,
   // translucent or fitted art, without painting behind opaque previews.
   if(!circle&&(getScaleType()!=ScaleType.CENTER_CROP||getDrawable()==null
     ||getDrawable().getOpacity()!=PixelFormat.OPAQUE))c.drawColor(placeholder);
   super.drawPhoto(c);
  }
  @Override protected void onSizeChanged(int w,int h,int ow,int oh){
   super.onSizeChanged(w,h,ow,oh);
   setOutlineProvider(coverOutline);setClipToOutline(true);invalidateOutline();
  }
 }
 final ViewOutlineProvider coverOutline=new ViewOutlineProvider(){
  @Override public void getOutline(View v,Outline outline){
   int w=v.getWidth(),h=v.getHeight();
   float radius=((Cover)v).circle?Math.min(w,h)*.5f:dp(frost?20:aurora?18:14);
   outline.setRoundRect(0,0,w,h,radius);
  }
 };
 void choosePerson(){deck.open(2);}
 View peopleHome(){
  Map<String,Vault.Item> files=new HashMap<>();
  for(Vault.Item x:vault.list)files.put(x.id,x);
  List<Person> matches=new ArrayList<>(people);
  LinearLayout body=row(true);body.setMotionEventSplittingEnabled(false);pad(body,16,0);
  homeTitle(body,"人物");
  EditText query=new EditText(this);directorySearch(body,query,"查找已命名的人物");
  DirectoryGrid faces=new DirectoryGrid(true);faces.attach(body);
  faces.setHorizontalSpacing(dp(6));faces.setVerticalSpacing(dp(10));
  BaseAdapter fa=new BaseAdapter(){
   public int getCount(){return matches.size();}
   public Object getItem(int pos){return matches.get(pos);}
   public long getItemId(int pos){return pos;}
   public View getView(int pos,View old,ViewGroup parent){
    Person p=matches.get(pos);
    LinearLayout card=(LinearLayout)old;
    int avatarSize=Math.max(dp(40),Math.min(dp(148),faces.getColumnWidth()-dp(8)));
    if(card==null){
     card=row(true);card.setGravity(Gravity.CENTER);pad(card,1,5);
     ImageView avatar=new Cover(true);
     add(card,avatar,avatarSize,avatarSize,0,3);
     TextView title=text("",14,fg,true);title.setGravity(Gravity.CENTER);title.setMaxLines(1);title.setEllipsize(TextUtils.TruncateAt.END);add(card,title,-1,-2,0,0);
     TextView amount=text("",12,muted,false);amount.setGravity(Gravity.CENTER);card.addView(amount);
    }
    ((TextView)card.getChildAt(1)).setText(p.name.isEmpty()?"未命名":p.name);
    ((TextView)card.getChildAt(2)).setText(p.ids.size()+" 张");
    ImageView pic=(ImageView)card.getChildAt(0);
    ViewGroup.LayoutParams lp=pic.getLayoutParams();
    if(lp.width!=avatarSize){lp.width=lp.height=avatarSize;pic.setLayoutParams(lp);}
    pic.setTag(p);pic.setImageDrawable(null);
    Vault.Item file=files.get(p.cover);guard(pic,file);
    // GridView asks for the image before the row has been attached to the window.
    if(file!=null)requestPreview(file,false,()->deck.pages[2]==body&&pic.getTag()==p,im->{
     if(im==null)return;
     int w=im.getWidth(),h=im.getHeight();
     int side=Math.max(1,Math.min(Math.min(w,h),(int)(Math.max(w*p.w,h*p.h)*1.65)));
     int x=Math.max(0,Math.min(w-side,(int)(w*(p.x+p.w/2))-side/2)),y=Math.max(0,Math.min(h-side,(int)(h*(p.y+p.h/2))-side/2));
     // A matrix shows only the face region without allocating a second bitmap.
     int edge=pic.getLayoutParams().width;
     float scale=(float)edge/side;
     Matrix crop=new Matrix();crop.setScale(scale,scale);crop.postTranslate(-x*scale,-y*scale);
     pic.setScaleType(ImageView.ScaleType.MATRIX);pic.setImageBitmap(im);pic.setImageMatrix(crop);
    });
    return card;
   }
  };
  faces.setAdapter(fa);
  faces.setOnItemClickListener((p,v,i,id)->{
   if(i<0||i>=matches.size())return;Person a=matches.get(i);setResults(3,a.name.isEmpty()?"未命名人物":a.name,a.ids);
  });
  query.addTextChangedListener(new TextWatcher(){
   public void onTextChanged(CharSequence s,int start,int before,int count){matches.clear();for(Person p:people)if(p.name.toLowerCase(Locale.ROOT).contains(s.toString().trim().toLowerCase(Locale.ROOT)))matches.add(p);fa.notifyDataSetChanged();}
   public void beforeTextChanged(CharSequence s,int a,int b,int c){}public void afterTextChanged(Editable e){}
  });
  TextView noFace=text(people.isEmpty()?"连接电脑后同步人物分组":"没有匹配的人物，试试其他名字",16,muted,false);noFace.setGravity(Gravity.CENTER);
  add(body,faces,-1,0,1,0);add(body,noFace,-1,0,1,0);faces.setEmptyView(noFace);return body;
 }
 void setResults(int type,String title,List<String> ids){
  if(type==3||(type==4&&deck.slot==1))deck.openDetail(type==3?2:1);
  hideSearch();tab=type;resultTitle=title;results.clear();int rank=0;for(String id:ids)results.put(id,rank++);
  setQuery("");note("");
 }
 void sceneDialog(){
  if(activeCard!=null)return;
  LinearLayout body=row(true);pad(body,18,8);
  EditText input=new EditText(this);styleInput(input,"例如 海边日落、多人合照");body.addView(input);
  LinearLayout examples=row(false);
  examples.setPadding(0,dp(6),0,dp(4));
  for(String word:new String[]{"猫","海边","合照"}){
   TextView sample=button(word,false,()->input.setText(word));
   pad(sample,4,8);sample.setMinHeight(dp(42));add(examples,sample,0,-2,1,3);
  }
  body.addView(examples);
  TextView label=Prompt.line(this,body,"由电脑匹配画面，显示最相似的 60 张。离线可查看已缓存的同词结果。",muted,false);
  LinearLayout documents=Prompt.group(this,body);
  CheckBox words=Prompt.check(this);words.setText("查截图和文档中的文字");documents.addView(words);
  TextView hint=Prompt.line(this,documents,"需电脑已建文字索引",muted,false);
  hint.setPaddingRelative(dp(38),0,0,dp(6));
  PromptCard dlg=new PromptCard(this,"画面搜索",body,null,null,"取消","搜索",null);
  Button submit=dlg.positive;
  submit.setOnClickListener(v->{
   if(activeCard!=dlg||!submit.isEnabled())return;
   String word=input.getText().toString().trim();
   if(word.isEmpty()||word.length()>100){label.setTextColor(warningColor);label.setText("请填写 1 至 100 个字符");return;}
   boolean useText=words.isChecked();
   submit.setEnabled(false);label.setTextColor(muted);label.setText("正在查找，首次加载模型需要几秒…");
   jobs.execute(()->{
    try{
     List<String> ids=useText?vault.textMatches(word):vault.find(word);String src=ids.remove(0);
     ui(()->{if(activeCard!=dlg)return;dlg.dismiss();setResults(4,word+"（"+src+"）",ids);});
    }catch(Exception e){ui(()->{if(activeCard!=dlg)return;label.setTextColor(warningColor);label.setText(reason(e));submit.setEnabled(true);});}
   });
  });
  input.setOnEditorActionListener((v,id,event)->{if(submit.isEnabled())submit.performClick();return true;});
  dlg.show();
 }


 String displayScope(String title){
  if(title.startsWith("相册 · "))return title.substring("相册 · ".length());
  if(title.startsWith("资料库 · "))return "分类  "+title.substring("资料库 · ".length());
  return title;
 }
 static final java.util.regex.Pattern PROTECTED_ALBUM=java.util.regex.Pattern.compile(".*(证件|卡包|卡证|钱包).*");
 String albumLabel(String path){
  String leaf=path.substring(path.lastIndexOf('/')+1);
  switch(leaf){
   case "Camera":return "相机";
   case "Screenshots":return "屏幕截图";
   case "ScreenRecords":case "ScreenRecorder":return "屏幕录制";
   case "Pictures":return "图片";
   case "Movies":return "影片";
   case "Download":return "下载";
   case "Bluetooth":return "蓝牙";
   default:return leaf;
  }
 }
 void chooseAlbum(){deck.open(1);}
 // The view belongs to the current deck and theme. Only an idle hidden
 // directory can reuse its widgets; an open query keeps its restoration path.
 final class AlbumDirectory extends BaseAdapter{
  final LinearLayout body=row(true);
  final Books manager=new Books(Main.this);
  final EditText input=new EditText(Main.this);
  final DirectoryGrid list=new DirectoryGrid(false);
  Map<String,ArrayList<Vault.Item>> members;
  Map<String,Vault.Item> covers;
  Map<String,Integer> counts;
  Map<String,Integer> repeats;
  Map<String,String> labels;
  List<String> all;
  List<String> visible;
  Map<String,List<String>> books;
  boolean reusable(){
   return !body.isShown()&&!list.scaling&&input.getText().length()==0
     &&((View)input.getParent()).getVisibility()==View.GONE;
  }
  void reload(){
   // The search index already groups every member. Derive cover and count
   // from those lists without allocating a boxed count for each photo.
   members=new HashMap<>();
   covers=new HashMap<>();
   counts=new HashMap<>();
   List<Vault.Item> catalog=vault.list;
   Map<String,List<String>> categories=new LinkedHashMap<>();
   for(Vault.Item item:catalog){
    members.computeIfAbsent(item.album,k->new ArrayList<>()).add(item);
    if(!item.category.isEmpty())categories.computeIfAbsent(item.category,k->new ArrayList<>()).add(item.id);
   }
   all=new ArrayList<>(members.keySet());
   Collections.sort(all); // preserve the original tie-break for identical labels
   for(String path:all){
    ArrayList<Vault.Item> group=members.get(path);
    counts.put(path,group.size());covers.put(path,group.get(0));
   }
   repeats=new HashMap<>();
   labels=new HashMap<>();
   for(String path:all){
    String name=albumLabel(path);labels.put(path,name);repeats.merge(name,1,Integer::sum);
   }
   all.sort(Comparator.comparingInt((String path)->path.endsWith("/DCIM/Camera")?0:path.contains("/MyAlbums/")?1:2)
     .thenComparing(labels::get,java.text.Collator.getInstance(Locale.CHINA)));
   visible=new ArrayList<>(all);
   books=new LinkedHashMap<>();
   for(Map.Entry<String,Set<String>> e:manager.all().entrySet()){
    String title="相册 · "+e.getKey();
    List<String> ids=new ArrayList<>(e.getValue());
    ids.removeAll(vault.pref.getStringSet(movement.hidden(title),Collections.emptySet()));
    books.put(title,ids);
   }
   for(Map.Entry<String,List<String>> e:categories.entrySet())books.put("资料库 · "+e.getKey(),e.getValue());
   // Keep virtual albums in the gallery, separate from real directory paths.
   Map<String,Vault.Item> byId=new HashMap<>();
   if(!books.isEmpty())for(Vault.Item x:catalog)byId.put(x.id,x);
   List<String> virtual=new ArrayList<>();
   for(Map.Entry<String,List<String>> entry:books.entrySet()){
    String key="\0"+entry.getKey();
    virtual.add(key);counts.put(key,entry.getValue().size());
    repeats.merge(displayScope(entry.getKey()),1,Integer::sum);
    for(String id:entry.getValue())if(byId.containsKey(id)){covers.put(key,byId.get(id));break;}
   }
   all.addAll(0,virtual);visible.addAll(0,virtual);
   list.source=catalog;list.groups=members;
   for(Map.Entry<String,List<String>> e:books.entrySet()){
    ArrayList<Vault.Item> items=new ArrayList<>();
    for(String id:e.getValue())if(byId.containsKey(id))items.add(byId.get(id));
    members.put("\0"+e.getKey(),items);
   }
   for(Map.Entry<String,ArrayList<Vault.Item>> e:members.entrySet()){
    String saved=vault.pref.getString("cover:"+e.getKey(),"");
    if(!saved.isEmpty())for(Vault.Item x:e.getValue())if(x.id.equals(saved)){covers.put(e.getKey(),x);break;}
   }
  }
  AlbumDirectory(){
   body.setMotionEventSplittingEnabled(false);pad(body,16,0);
   homeTitle(body,"我的相册");
   directorySearch(body,input,"相册名、文件名、地点或日期");list.attach(body);
   reload();
   directoryAction(body,"more","更多相册选项",()->{
    LinearLayout options=row(true);pad(options,12,4);
    android.app.AlertDialog menu=new Prompt(Main.this).setTitle("相册选项").setView(options).create();
    Ui.row(Main.this,options,"grid","相册排列",list.columns+" 列",()->{menu.dismiss();list.picker();});
    Ui.row(Main.this,options,"screen","同步相册",manager.status(),()->{menu.dismiss();manager.request(true);});
    if(visiblePage(HomeSwipe.AI))AlbumAssistant.card(Main.this,options);
    menu.show();
   }).setTag("albumOptions");
   TextView create=headerIcon("albumAdd","新建相册",()->manager.create(Collections.emptyList()));
   create.setTag("albumCreate");
   ((LinearLayout)body.getChildAt(0)).addView(create,dp(44),dp(46));
   list.setHorizontalSpacing(dp(12));list.setVerticalSpacing(dp(14));
   list.setSelector(new ColorDrawable(Color.TRANSPARENT));
   list.setAdapter(this);
   list.setOnItemLongClickListener((v,c,i,id)->{
    if(i<0||i>=visible.size())return false;
    String path=visible.get(i);
    if(path.startsWith("\0")&&vault.pref.contains(movement.hidden(path.substring(1)))&&covers.get(path)==null){
     new Prompt(Main.this).setTitle("恢复本机移出项？").setNegativeButton("取消",null).setPositiveButton("恢复",(d,j)->{
      vault.pref.edit().remove(movement.hidden(path.substring(1))).apply();deck.invalidatePage(1);
     }).show();return true;
    }
    movement.covers(path,members.get(path),covers.get(path));return true;
   });
   list.setOnItemClickListener((v,c,i,id)->{if(i>=0&&i<visible.size()){String target=visible.get(i);
     movement.origin(((ViewGroup)c).getChildAt(0));
     if(target.startsWith("\0")){String key=target.substring(1);setResults(4,key,books.get(key));}
     else{album=target;go(1);}movement.unfold(false);}});
   TextView none=text("没有匹配的相册",16,muted,false);none.setGravity(Gravity.CENTER);
   add(body,list,-1,0,1,0);add(body,none,-1,0,1,0);list.setEmptyView(none);
   input.addTextChangedListener(new TextWatcher(){
    public void onTextChanged(CharSequence q,int a,int b,int c){
     visible.clear();
     String term=q.toString().trim().toLowerCase(Locale.ROOT);
     if(term.isEmpty())visible.addAll(all);
     else{
      AlbumQuery query=new AlbumQuery(term,java.time.LocalDate.now());
      for(String name:all){
       String label=(name.startsWith("\0")?displayScope(name.substring(1)):albumLabel(name)+" "+name).toLowerCase(Locale.ROOT);
       if(label.contains(term)){visible.add(name);continue;}
       List<Vault.Item> photos=members.get(name);
       if(photos==null)continue;
       // All terms must match one member, never combine different photos' dates and places.
       for(Vault.Item photo:photos){
        if(!query.dateMatches(photo.date)||query.memory()&&photo.noMemory)continue;
        if(!query.hasWords()||query.matches(label+" "+photo.name.toLowerCase(Locale.ROOT)+" "+photo.date+" "+areas.optString(photo.tag,"").toLowerCase(Locale.ROOT))){
         visible.add(name);break;
        }
       }
      }
     }
     notifyDataSetChanged();
    }
    public void beforeTextChanged(CharSequence s,int a,int b,int c){}
    public void afterTextChanged(Editable v){}
   });
  }
   public int getCount(){return visible.size();}
   public String getItem(int i){return visible.get(i);}
   public long getItemId(int i){return i;}
   public View getView(int i,View old,ViewGroup parent){
    String path=getItem(i),label=path.startsWith("\0")?displayScope(path.substring(1)):labels.get(path);
    LinearLayout cell=(LinearLayout)old;
    if(cell==null){
     cell=row(true);
     ImageView art=new Cover(false);art.setScaleType(ImageView.ScaleType.CENTER_CROP);
     art.setImportantForAccessibility(View.IMPORTANT_FOR_ACCESSIBILITY_NO);
     add(cell,art,-1,dp(120),0,0);
     LinearLayout names=row(true);names.setPadding(dp(3),dp(7),dp(3),0);add(cell,names,-1,-2,0,0);
     TextView name=text("",16,fg,true);name.setMaxLines(2);name.setEllipsize(TextUtils.TruncateAt.END);names.addView(name);
     TextView sub=text("",13,muted,false);sub.setSingleLine();sub.setEllipsize(TextUtils.TruncateAt.MIDDLE);
     names.addView(sub);
     TextView amount=text("",14,muted,false);amount.setPadding(dp(3),dp(2),0,0);cell.addView(amount);
    }
    cell.getChildAt(1).setAlpha(1);cell.getChildAt(2).setAlpha(1);
    boolean picked=tab==1&&path.equals(album);
    cell.setBackground(picked?fill(pale,16):null);
    LinearLayout names=(LinearLayout)cell.getChildAt(1);
    TextView title=(TextView)names.getChildAt(0),hint=(TextView)names.getChildAt(1);
    title.setText(label);title.setTextColor(picked?green:fg);
    boolean duplicate=repeats.get(label)>1;
    hint.setVisibility(duplicate?View.VISIBLE:View.GONE);
    if(duplicate)hint.setText(path.startsWith("\0")?"相册":path.contains("/")?path.substring(0,path.lastIndexOf('/')):"根目录");
    ((TextView)cell.getChildAt(2)).setText(counts.get(path)+" 项");
    ImageView art=(ImageView)cell.getChildAt(0);
    art.getLayoutParams().height=Math.max(dp(54),Math.round(list.getColumnWidth()*.79f));
    Vault.Item cover=covers.get(path);
    if(cover==null||maskDocuments&&PROTECTED_ALBUM.matcher(label).matches()&&!suspect(cover)){
     guard(art,null);art.setTag(null);art.setImageDrawable(null);
    }else{
     guard(art,cover);String key=cover.key();art.setTag(key);
     Bitmap ready=cache.get(key);
     if(ready!=null)art.setImageBitmap(ready);
     else{
      art.setImageBitmap(fallback(key));
      requestPreview(cover,false,()->deck.pages[1]==body&&key.equals(art.getTag()),((Cover)art)::replaceFixed);
     }
    }
    art.setContentDescription(label+"，长按更换封面");
    return cell;
   }
 }
 void emptyState(){
  String title,hint,action;
  Runnable run;
  if(!q.isEmpty()){
   title="没有匹配的照片或视频";hint="换个关键词，或清除当前的搜索条件。";
   action="清除搜索";run=()->{setQuery("");search.requestFocus();};
  }else if(vault.list.isEmpty()){
   title="还没有离线预览";hint="连接电脑同步预览，或在「管理」中导入离线包。不会自动删除手机原件。";
   action="连接电脑";run=this::connectDialog;
  }else{
   action="浏览全部照片";run=()->go(0);
   if(tab==FAVORITES){title="还没有收藏";hint="打开照片，轻点底部的爱心。";}
   else if(tab==6){title="还没有保留项目";hint="长按缩略图，选择要保留在手机上的照片。";}
   else if(tab==5){title="暂无疑似证件";hint="识别出的证件照片会在这里显示。";}
   else if(tab==2){title="还没有视频";hint="同步后，视频会集中显示在这里。";}
   else if(tab==SHOTS){title="还没有截屏";hint="按文件名和相册目录识别截屏。";}
   else if(tab==0&&vault.pref.getBoolean("hideShots",false)){
    title="当前筛选没有结果";hint="你可以在筛选中重新显示截屏。";action="调整筛选";run=this::collections;
   }else{title="这里还没有照片";hint="试试浏览其他相册。";}
  }
  emptyTitle.setText(title);empty.setText(hint);emptyAction.setText(action);
  Runnable task=run;emptyAction.setOnClickListener(v->task.run());
 }
 void updateTimes(){
  if(find.getVisibility()!=View.VISIBLE)return;
  Set<String> words=new HashSet<>(Arrays.asList(q.split("\\s+")));
  for(Map.Entry<String,TextView> entry:timeChips.entrySet()){
   boolean on=words.contains(entry.getKey());TextView chip=entry.getValue();
   if(chip.isSelected()==on)continue;
   chip.setText(entry.getKey());chip.setSelected(on);chip.setTextColor(on?green:muted);chip.setBackground(touchSurface(on?(green&0xffffff)|0x22000000:Color.TRANSPARENT,18));
  }
 }
 void filter(){
  if(grid==null||selection.active)return;
  movement.expandDock();
  boolean hide=vault.pref.getBoolean("hideShots",false);
  boolean entire=tab==0&&!hide&&q.isEmpty();
  List<Vault.Item> all=vault.list;
  // Only reuse physical groups from the same catalog. Search, virtual
  // albums and a pending directory refresh retain the full filter path.
  List<Vault.Item> groupItems=null;
  if(tab==1&&q.isEmpty()&&!album.startsWith("\0")&&deck.pages[1]!=null&&!deck.stale[1]){
   DirectoryGrid index=deck.pages[1].findViewWithTag("directory");
   if(index!=null&&index.source==all&&index.groups!=null)groupItems=index.groups.get(album);
  }
  List<Vault.Item> next=entire?all:groupItems!=null?groupItems:new ArrayList<>();
  AlbumQuery query=q.isEmpty()?null:new AlbumQuery(q,java.time.LocalDate.now());
  if(!entire&&groupItems==null)for(Vault.Item x:all){
   if((tab==3||tab==4)&&!results.containsKey(x.id)||tab==5&&!suspect(x)||tab==6&&!kept(x))continue;
   if(tab==1&&!album.equals(x.album)||tab==2&&!x.video)continue;
   if(!visibleInCollection(x,hide))continue;
   if(query!=null&&(!query.dateMatches(x.date)||query.memory()&&x.noMemory))continue;
   if(query!=null&&query.hasWords()){
    String index=(x.searchNotes+" "+x.name+" "+x.date+" "+areas.optString(x.tag,"")+" "+x.album.replace("手机/2024-04-08/","手机/")+" "+named.getOrDefault(x.id,"")+(x.video?" 视频":" 照片 图片")+(x.album.endsWith("/Camera")?" 相机":"")+(x.album.endsWith("/Screenshots")?" 截图":"")).toLowerCase(Locale.ROOT);
    if(!query.matches(index))continue;
   }
   next.add(x);
  }
  if(tab==4)Collections.sort(next,Comparator.comparingInt(x->results.get(x.id)));
  if(find.getVisibility()==View.VISIBLE&&next.size()<shown.size())Motion.filterOut(this,grid,next);
  ((PinchGrid)grid).resetZoom();shown=next;nav();
  updateTimes();if(next.isEmpty())emptyState();
  String scope=tab==ON_DAY?dayFilter:tab==3?resultTitle:tab==4?displayScope(resultTitle):tab==1?albumLabel(album):"";
  if(scope.contentEquals(heading.getText()))scope="";
  group.setText((scope.isEmpty()?"":scope+"    ")+next.size()+" 项");
  ((PinchGrid)grid).signal=-1;
  adapter.rebuild();months.reset();adapter.notifyDataSetChanged();grid.setSelectionFromTop(0,0);
 }
 FrameLayout pinned;
 int pinnedIndex=-1;
 void syncHeaderPhotos(){
  if(!photoHeader||adapter.rows.isEmpty())return;
  int start=0;
  while(start+1<grid.getChildCount()&&grid.getChildAt(start).getBottom()<=dp(32))start++;
  int pos=grid.getFirstVisiblePosition()+start;
  if(pos<0||pos>=adapter.rows.size())return;
  GridAdapter.DayRow row=adapter.rows.get(pos);
  // Keep the daylight tint stable while browsing the same date.
  int index=!night&&row.header>=0&&row.header<adapter.rows.size()
    ?adapter.rows.get(row.header).start:row.start;
  if(headerIndex!=index){
   headerIndex=index;
   deck.timeline.invalidate();
  }
 }
 int dayInset(){return tab==0?dp(GridScale.compact(cols)?6:12):0;}
 boolean compactSearch;
 int summaryInset(){return selection.active||compactSearch?0:dp(32);}
 int photoEdge(){
  boolean cover=photoHeader&&!selection.active&&pinned!=null&&pinned.getVisibility()==View.VISIBLE;
  return summaryInset()+(cover?dp(HEADER_FADE_DP):0);
 }
 View pinnedSource;
 // Later days include extra space above the text. Hand off at the text baseline,
 // not the start of that space, so neither heading jumps as the next day arrives.
 int dateAnchor(View row){return row.getTop()+row.getPaddingTop()-dp(6);}
 final Rect dateClip=new Rect();
 void pinDay(){
  pinnedSource=null;
  if(pinned==null)return;
  int first=grid.getFirstVisiblePosition();
  List<GridAdapter.DayRow> rows=adapter.rows;
  int start=0;
  if(photoHeader)syncHeaderPhotos();
  int inset=summaryInset();
  while(start+1<grid.getChildCount()&&grid.getChildAt(start).getBottom()<=inset)start++;
  first+=start;
  if(tab==4||first<0||first>=rows.size()||grid.getChildCount()==0||
     rows.get(first).heading&&dateAnchor(grid.getChildAt(start))>=inset){
   pinned.setVisibility(View.GONE);return;
  }
  int header=rows.get(first).header;
  if(header<0||header>=rows.size()||!rows.get(header).heading){pinned.setVisibility(View.GONE);return;}
  if(first==header)pinnedSource=grid.getChildAt(start);
  if(pinnedIndex!=header){
   pinnedIndex=header;
   LinearLayout v=(LinearLayout)adapter.getView(header,pinned.getChildAt(0),grid);
   int side=dayInset();
   v.setPadding(side+v.getPaddingLeft(),dp(6),side+v.getPaddingRight(),v.getPaddingBottom());
   if(v.getParent()==null)pinned.addView(v,new FrameLayout.LayoutParams(-1,-2));
  }
  pinned.setVisibility(View.VISIBLE);
  // ListView can publish its first scroll while the parent is already laying out.
  // In that pass the previously GONE sibling has skipped measurement.
  if(pinned.getMeasuredHeight()==0&&grid.getWidth()>0){
   pinned.measure(View.MeasureSpec.makeMeasureSpec(grid.getWidth()+2*dayInset(),View.MeasureSpec.EXACTLY),
     View.MeasureSpec.makeMeasureSpec(0,View.MeasureSpec.UNSPECIFIED));
  }
  int shift=0;
  for(int j=1;start+j<grid.getChildCount()&&first+j<rows.size();j++){
   if(rows.get(first+j).heading){
    shift=Math.min(0,dateAnchor(grid.getChildAt(start+j))-inset-pinned.getMeasuredHeight());break;
   }
  }
  // Finish fading within the top padding, before the departing glyphs get cut in half.
  int padding=pinned.getChildAt(0).getPaddingTop();
  pinned.setAlpha(shift==0?1f:Math.max(0f,1f+shift/(float)Math.max(1,padding)));
  pinned.setTranslationY(shift);
  // The outgoing date can slide under the summary, but never paint over its controls.
  if(shift<0)dateClip.set(0,-shift,pinned.getMeasuredWidth(),pinned.getMeasuredHeight());
  pinned.setClipBounds(shift<0?dateClip:null);
 }
 // Reuse the same preview across grid, film strip and adjacent viewer pages.
 // No ImageView operations run on workers. Stale subscribers are pruned before IO.
 final class Preview {
  final Vault.Item item;
  final ArrayList<Target> targets=new ArrayList<>();
  Preview(Vault.Item x){item=x;}
 }
 static final class Target {
  final java.util.function.BooleanSupplier active;
  final java.util.function.Consumer<Bitmap> show;
  Target(java.util.function.BooleanSupplier a,java.util.function.Consumer<Bitmap> s){active=a;show=s;}
 }
 final Map<String,Preview> loading=new HashMap<>();
 final ArrayDeque<Preview> pending=new ArrayDeque<>();
 int loadingCount;
 void requestPreview(Vault.Item x,boolean priority,java.util.function.BooleanSupplier active,java.util.function.Consumer<Bitmap> show){
  Bitmap ready=cache.get(x.key());
  if(ready!=null){show.accept(ready);return;}
  Preview work=loading.get(x.key());
  if(work==null){
   work=new Preview(x);loading.put(x.key(),work);
   if(priority)pending.addFirst(work);else pending.addLast(work);
  }else if(priority&&pending.remove(work))pending.addFirst(work);
  work.targets.add(new Target(active,show));pumpPreviews();
 }
 void pumpPreviews(){
  if(images.isShutdown()||pausedPreviews)return;
  while(loadingCount<3&&!pending.isEmpty()){
   Preview work=pending.removeFirst();
   work.targets.removeIf(t->!t.active.getAsBoolean());
   if(work.targets.isEmpty()){loading.remove(work.item.key());continue;}
   loadingCount++;
   // Release a decoder before the traversal barrier only during a stationary
   // grid fill. Scrolling and viewer work keep normal main-queue priority.
   boolean fill=!skeletons.scrolling&&grid!=null&&deck!=null&&deck.mainGrid()&&grid.isShown()&&!pending.isEmpty();
   images.execute(()->{
    Bitmap result=vault.thumb(work.item);
    Message done=Message.obtain(handler,()->{
     if(isFinishing()||isDestroyed())return;
     loadingCount--;
     if(loading.remove(work.item.key(),work)&&result!=null){
      cache.put(work.item.key(),result);
      if(photoHeader&&deck!=null){
       int start=Math.max(0,headerIndex);
       for(int i=start;i<Math.min(shown.size(),start+8);i++)if(shown.get(i)==work.item){
        deck.timeline.postInvalidateOnAnimation();break;
       }
      }
      if(months!=null&&months.revealed)months.bubble.postInvalidateOnAnimation();
      for(Target t:work.targets)if(t.active.getAsBoolean())t.show.accept(result);
     }
     pumpPreviews();
    });
    if(fill)done.setAsynchronous(true);
    done.sendToTarget();
   });
  }
 }
 // The combined bitmap budget is below 27 MiB. A 40px overview tile normally
 // takes about 2.4 KB. An 80px tile is reused on wider grids and while zooming.
 LruCache<String,Bitmap> tileCache(int kb){
  return new LruCache<String,Bitmap>(kb){
   protected int sizeOf(String id,Bitmap b){return Math.max(1,(b.getAllocationByteCount()+1023)/1024);}
  };
 }
 final LruCache<String,Bitmap> tiles=tileCache(4096),microTiles=tileCache(5120);
 final LinkedHashSet<MiniTile> tinyPending=new LinkedHashSet<>();
 final int tileWorkers=Runtime.getRuntime().availableProcessors()>=6?3:2;
 int tinyRunning;
 volatile int tinyEpoch;
 boolean tinyPosted,pausedPreviews;
 Bitmap fallback(String key){
  Bitmap b=tiles.get(key);return b==null?microTiles.get(key):b;
 }
 void clearPreviews(){
  if(months!=null)months.bubble.resetPreview();
  deck.invalidatePage(1);deck.invalidatePage(2);deck.invalidatePage(4);
  tinyEpoch++;tinyPending.clear();loading.clear();pending.clear();
  microTiles.evictAll();tiles.evictAll();cache.evictAll();
 }
 void requestTiny(){
  if(tinyPosted||pausedPreviews||tinyPending.isEmpty()||tinyRunning>=tileWorkers||images.isShutdown())return;
  tinyPosted=true;if(grid!=null)grid.postOnAnimation(this::pumpTiny);else handler.post(this::pumpTiny);
 }
 final class TileJob{
  final MiniTile tile;
  final Vault.Item item;
  final int token;
  Bitmap result;
  TileJob(MiniTile t){tile=t;item=(Vault.Item)t.getTag();token=t.token;}
 }
 void pumpTiny(){
  tinyPosted=false;
  if(pausedPreviews||isDestroyed()||isFinishing()||images.isShutdown())return;
  if(!GridScale.compact(cols)){tinyPending.clear();return;}
  boolean micro=cols>=16;
  int generation=tinyEpoch;
  boolean first=tinyRunning==0;
  while(tinyRunning<tileWorkers&&!tinyPending.isEmpty()){
   int size=first?1:micro?24:12;first=false;
   ArrayList<TileJob> batch=new ArrayList<>(size);
   Iterator<MiniTile> it=tinyPending.iterator();
   while(it.hasNext()&&batch.size()<size){
    MiniTile tile=it.next();it.remove();
    if(!tile.needsLoad||!tile.isAttachedToWindow()||!(tile.getParent() instanceof View)
       ||((View)tile.getParent()).getParent()!=grid)continue;
    tile.needsLoad=false;
    batch.add(new TileJob(tile));
   }
   if(batch.isEmpty())break;
   tinyRunning++;
   images.execute(()->{
    for(TileJob job:batch){
     if(generation!=tinyEpoch||Thread.currentThread().isInterrupted())break;
     if(job.tile.token!=job.token)continue;
     String key=job.item.key();
     Bitmap b=tiles.get(key);
     if(micro&&b==null)b=microTiles.get(key);
     if(b==null)b=cache.get(key);
     if(b==null)b=vault.tiny(job.item,micro);
     job.result=b;
    }
    ui(()->{
     tinyRunning--;
     if(generation==tinyEpoch&&months!=null&&months.revealed)months.bubble.postInvalidateOnAnimation();
     if(generation==tinyEpoch)for(TileJob job:batch){
      Bitmap b=job.result;if(b==null)continue;
      String key=job.item.key();
      if(Math.max(b.getWidth(),b.getHeight())<=48)microTiles.put(key,b);
      else if(Math.max(b.getWidth(),b.getHeight())<=96)tiles.put(key,b);
      if(job.tile.token==job.token&&job.tile.getTag()==job.item){
       if(job.tile.cold!=null)job.tile.cold.loaded();
       job.tile.image=b;job.tile.repaint();
      }
     }
     requestTiny();
    });
   });
  }
 }
 // All tiles are drawn on the UI thread, so one set of drawing tools suffices.
 final Paint plainTilePaint=new Paint(Paint.ANTI_ALIAS_FLAG|Paint.FILTER_BITMAP_FLAG);
 final Paint tilePaint=new Paint(Paint.ANTI_ALIAS_FLAG|Paint.FILTER_BITMAP_FLAG);
 final Rect tileSource=new Rect(),tileDest=new Rect();
 // Dense grids can fit hundreds of tiles on screen. Record one display list
 // per row, keeping real child views for taps, drag selection and accessibility.
 class MiniStrip extends LinearLayout{
  MiniStrip(){
   super(Main.this);setOrientation(HORIZONTAL);setGravity(Gravity.CENTER_VERTICAL);
   setBaselineAligned(false);
  }
  @Override protected void dispatchDraw(Canvas canvas){
   // Dense rows are usually warm, undecorated thumbnails. Draw those in row
   // coordinates, with no per-tile canvas transform or mutable alpha state.
   for(int i=0,count=getChildCount();i<count;i++){
    MiniTile tile=(MiniTile)getChildAt(i);
    if(tile.getVisibility()!=VISIBLE||tile.getAlpha()==0)continue;
    Bitmap image=tile.image;
    if(!selection.active&&image!=null&&!tile.masked&&tile.cold==null&&!fitTiles&&!tile.movie&&!tile.star&&!tile.protectedItem&&!tile.isSelected()&&tile.inset==1){
     int w=image.getWidth(),h=image.getHeight(),side=Math.min(w,h);
     tileSource.set((w-side)/2,(h-side)/2,(w-side)/2+side,(h-side)/2+side);
     tileDest.set(tile.getLeft(),tile.getTop(),tile.getRight(),tile.getBottom());
     canvas.drawBitmap(image,tileSource,tileDest,plainTilePaint);
    }else{
     int origin=canvas.save();
     canvas.translate(tile.getLeft(),tile.getTop());
     tile.paintTile(canvas);
     canvas.restoreToCount(origin);
    }
   }
  }
 }
 final Motion.Batch skeletons=new Motion.Batch();
 Ui.Symbol tileExpand;
 class MiniTile extends View{
  boolean previewTap;
  int previewSide(){return Math.min(dp(30),Math.min(getWidth(),getHeight())/2);}
  boolean corner(MotionEvent e){return e.getX()>=getWidth()-previewSide()&&e.getY()<previewSide();}
  @Override public boolean onTouchEvent(MotionEvent e){
   switch(e.getActionMasked()){
    case MotionEvent.ACTION_DOWN:previewTap=selection.active&&corner(e);break;
    case MotionEvent.ACTION_UP:previewTap&=corner(e);break;
    case MotionEvent.ACTION_CANCEL:previewTap=false;break;
   }
   return super.onTouchEvent(e);
  }
  @Override public void onInitializeAccessibilityNodeInfo(android.view.accessibility.AccessibilityNodeInfo node){
   super.onInitializeAccessibilityNodeInfo(node);
   if(selection.active)node.addAction(new android.view.accessibility.AccessibilityNodeInfo.AccessibilityAction(0x01000155,"放大查看"));
  }
  @Override public boolean performAccessibilityAction(int action,Bundle args){
   if(action==0x01000155&&selection.active&&index<shown.size()&&getTag()==shown.get(index)){show(index);return true;}
   return super.performAccessibilityAction(action,args);
  }
  Motion.Batch.Cold cold;
  Bitmap image;
  boolean star,movie,protectedItem,masked;
  int index;
  volatile int token;
  boolean needsLoad,wasSelecting;
  MiniTile(){
   super(Main.this);
   setOnClickListener(v->{
    if(index>=shown.size()||getTag()!=shown.get(index))return;
    if(previewTap&&selection.active){previewTap=false;show(index);return;}
    if(!selection.active&&cols>=12){
     int y=((View)getParent()).getTop()+getHeight()/2;
     resizeGrid(5,index,y);((PinchGrid)grid).hint(index);
    }else toggleItem(index);
   });
   setOnLongClickListener(v->{
    if(index<shown.size()&&getTag()==shown.get(index))((PinchGrid)grid).beginDrag(index);
    return true;
   });
  }
  void bind(int i){
   if(cold!=null)cold.cancel();
   previewTap=false;index=i;Vault.Item item=shown.get(i);setTag(item);setAlpha(1f);
   token++;tinyPending.remove(this);
   String key=item.key();
   image=tiles.get(key);
   if(image==null&&cols>=16)image=microTiles.get(key);
   if(image==null)image=cache.get(key);
   needsLoad=image==null;
   if(needsLoad){
    if(cols<16)image=microTiles.get(key);
    if(image==null&&!grid.isPressed())cold=skeletons.offer(this,green);
    tinyPending.add(this);requestTiny();
   }
   mark();
  }
  Vault.Item bound;float inset=1;android.animation.ValueAnimator insetMotion;
  void mark(){
   Vault.Item item=(Vault.Item)getTag();
   star=favorite(item);movie=item.video;protectedItem=kept(item);masked=shielded(item);
   boolean chosen=selection.active&&selection.has(item.tag);
   float target=chosen?.89f:1f;
   if(bound!=item||!Motion.enabled()||!isAttachedToWindow()){
    if(insetMotion!=null)insetMotion.cancel();inset=target;
   }else if(chosen!=isSelected()){
    if(insetMotion!=null)insetMotion.cancel();
    insetMotion=android.animation.ValueAnimator.ofFloat(inset,target);insetMotion.setDuration(150);
    insetMotion.addUpdateListener(a->{inset=(float)a.getAnimatedValue();repaint();});insetMotion.start();
   }
   bound=item;wasSelecting=selection.active;setSelected(chosen);
   repaint();
  }
  void repaint(){
   if(getParent() instanceof MiniStrip)((MiniStrip)getParent()).invalidate();
   else invalidate();
  }
  @Override public CharSequence getContentDescription(){
   if(!(getTag() instanceof Vault.Item))return super.getContentDescription();
   Vault.Item item=(Vault.Item)getTag();
   return item.name+(movie?"，视频":"")+(star?"，已收藏":"")+
     (protectedItem?"，已保留":"")+(isSelected()?"，已选":"")+
     (!selection.active&&cols>=12?"，轻点展开这一天":"");
  }
  protected void onAttachedToWindow(){
   super.onAttachedToWindow();
   if(image==null)needsLoad=true;
   if(needsLoad){
    tinyPending.add(this);
    // Start the leading tile as soon as the first row attaches. Its disk read
    // overlaps the measure/layout of the remaining hundreds of cells.
    if(tinyRunning==0&&tinyPending.size()<=cols)pumpTiny();
    requestTiny();
   }
  }
  protected void onDetachedFromWindow(){
   if(cold!=null)cold.cancel();
   token++;tinyPending.remove(this);image=null;needsLoad=true;super.onDetachedFromWindow();
  }
  protected void onDraw(Canvas c){paintTile(c);}
  void paintTile(Canvas c){
   if(inset==1)paintContents(c);
   else{int save=c.save();c.scale(inset,inset,getWidth()*.5f,getHeight()*.5f);paintContents(c);c.restoreToCount(save);}
   if(selection.active){
    int side=previewSide(),x=getWidth()-side/2,y=side/2,r=side*2/5;
    tilePaint.setStyle(Paint.Style.FILL);tilePaint.setColor(0xa5000000);c.drawCircle(x,y,r,tilePaint);
    if(tileExpand==null)tileExpand=new Ui.Symbol(Main.this,"previewPhoto",16,Color.WHITE);
    tileExpand.setBounds(x-r,y-r,x+r,y+r);tileExpand.draw(c);
   }
  }
  void paintContents(Canvas c){
   Paint pen=tilePaint;
   Rect from=tileSource,to=tileDest;
   int n=getWidth();to.set(0,0,n,getHeight());
   pen.setStyle(Paint.Style.FILL);
   if(masked){
    pen.setColor((frost&&night)?0xff39383c:(pale|0xff000000));c.drawRect(to,pen);pen.setColor(green|0xff000000);
    portrait(c,n,getHeight());
   }else{
   if(image==null||fitTiles||cold!=null){pen.setColor(placeholder);c.drawRect(to,pen);}
   if(cold!=null&&image==null&&!cold.swept)skeletons.sweep(c,cold.phase,n,getHeight());
   if(image!=null){
    int w=image.getWidth(),h=image.getHeight(),side=Math.min(w,h);
    if(fitTiles){
     from.set(0,0,w,h);
     int dw=Math.max(1,n*w/Math.max(w,h)),dh=Math.max(1,n*h/Math.max(w,h));
     to.set((n-dw)/2,(n-dh)/2,(n-dw)/2+dw,(n-dh)/2+dh);
    }else from.set((w-side)/2,(h-side)/2,(w-side)/2+side,(h-side)/2+side);
    pen.setStyle(Paint.Style.FILL);pen.setAlpha(cold==null?255:Math.round(255*cold.phase));
    c.drawBitmap(image,from,to,pen);
   }
   }
   if(!isSelected()&&!star&&!movie&&!protectedItem)return;
   float r=Math.min(dp(4),n*.135f);
   pen.setStyle(Paint.Style.FILL);
   if(isSelected()){
    pen.setColor(frost?0x88242427:aurora?0x803c3d9e:0x7704433b);c.drawRect(0,0,n,getHeight(),pen);pen.setColor(white);pen.setStrokeCap(Paint.Cap.ROUND);
    pen.setStrokeWidth(Math.max(2,r*.75f));
    c.drawLine(n*.26f,n*.5f,n*.44f,n*.68f,pen);c.drawLine(n*.44f,n*.68f,n*.76f,n*.32f,pen);
   }else{
    if(!selection.active&&!masked&&(star||protectedItem)){
     pen.setColor(white);c.drawCircle(n-r*1.65f,r*1.65f,r*1.25f,pen);
     pen.setColor(star?0xffd73c61:(frost?0xff333236:aurora?0xff5345bd:0xff137465));c.drawCircle(n-r*1.65f,r*1.65f,r,pen);
    }
    if(movie){
     pen.setColor((frost?0xbe18181a:aurora?0xbe0c1030:0xbe0c1718));c.drawCircle(r*2,n-r*2,r*1.65f,pen);
     pen.setColor(white);pen.setStrokeWidth(r*.8f);pen.setStrokeCap(Paint.Cap.BUTT);
     c.drawLine(r*1.62f,n-r*2.75f,r*1.62f,n-r*1.25f,pen);
     c.drawLine(r*2.29f,n-r*2.5f,r*2.29f,n-r*1.5f,pen);
     c.drawLine(r*2.8f,n-r*2.27f,r*2.8f,n-r*1.73f,pen);
    }
   }
  }
 }
 class GridAdapter extends BaseAdapter {
  final ArrayList<DayRow> rows=new ArrayList<>();
  int[] positionByPhoto=new int[0];
  class DayRow{
   int start,end,header;boolean heading;String day,area;
   DayRow(int a,int b,boolean head,String date,String place){start=a;end=b;heading=head;day=date;area=place;}
  }
  final ArrayList<DayRow> sections=new ArrayList<>();
  List<Vault.Item> lastItems;
  JSONObject lastPlaces;
  int lastPrecision=-1;
  int lastColumns=-1;
  int style=Mosaic.GRID;
  final Mosaic.Band target=new Mosaic.Band();
  int photoRow(int index){
   int row=rowAt(index);
   return row<rows.size()&&rows.get(row).heading?row+1:row;
  }
  int availableWidth(){
   int w=grid.getWidth()>0?grid.getWidth():getResources().getDisplayMetrics().widthPixels;
   return w-grid.getPaddingLeft()-grid.getPaddingRight();
  }
  Rect tileBounds(int row,int index){
   DayRow r=rows.get(row);
   int k=index-r.start;
   if(style==Mosaic.GRID){
    if(featuredGrid&&cols==3&&tab==0){
     Rect rect=new Rect();
     coverCell(rect,availableWidth(),r,k);
     return rect;
    }
    int edge=cellSize(cols),left=k*(availableWidth()+gap(cols))/cols;
    return new Rect(left,0,(k+1)*(availableWidth()+gap(cols))/cols-gap(cols),edge);
   }
   target.arrange(style,shown,r.start,r.end-r.start,cols,availableWidth(),gap(cols));
   int x=target.left[k],y=target.top[k];
   return new Rect(x,y,x+target.width[k],y+target.height[k]);
  }
  void coverCell(Rect rect,int width,DayRow r,int k){
   int gap=gap(3),span=r.start==0?(r.end==1?3:2):1;
   int col=k==0?0:k+span-1,end=col+(k==0?span:1);
   rect.set(col*(width+gap)/3,0,end*(width+gap)/3-gap,Math.round((width-2*gap)/3f*1.1f));
  }
  final Rect slotBounds=new Rect();
  int buffered=-1;
  void prefetch(int next){
   if(style==Mosaic.GRID||pausedPreviews||next==buffered||next>=rows.size())return;
   if(rows.get(next).heading)next++;
   if(next>=rows.size()||next==buffered)return;
   buffered=next;
   DayRow r=rows.get(next);
   // The next band's first line only. Vault.thumb reads the local preview cache.
   for(int j=r.start;j<Math.min(r.end,r.start+cols);j++){
    Vault.Item item=shown.get(j);
    if(cache.get(item.key())!=null||loading.containsKey(item.key()))continue;
    int expected=next,index=j;
    requestPreview(item,false,()->buffered==expected&&index<shown.size()&&shown.get(index)==item&&!pausedPreviews,b->{});
   }
  }
  final ArrayList<DayRow> recycled=new ArrayList<>();
  boolean lastFeatured;
  void rebuild(){
   pinnedIndex=-1;if(pinned!=null)pinned.setVisibility(View.GONE);
   int precision=tab==4?0:GridScale.precision(cols);
   int nextStyle=GridScale.compact(cols)?Mosaic.GRID:chosenLayout();
   if(lastItems==shown&&lastPlaces==areas&&lastPrecision==precision&&lastColumns==cols&&lastFeatured==featuredGrid&&style==nextStyle&&!rows.isEmpty())return;
   style=nextStyle;buffered=-1;
   lastColumns=cols;lastFeatured=featuredGrid;
   for(DayRow row:rows)if(!row.heading&&recycled.size()<4096)recycled.add(row);
   rows.clear();
   if(lastItems!=shown||lastPlaces!=areas||lastPrecision!=precision){
    sections.clear();lastItems=shown;lastPlaces=areas;lastPrecision=precision;
    for(int i=0;i<shown.size();){
     String period=shown.get(i).date.substring(0,precision);
     int end=i;
     LinkedHashSet<String> places=null;
     boolean hasPlaces=precision==10&&areas.length()!=0;
     while(end<shown.size()&&shown.get(end).date.startsWith(period)){
      if(hasPlaces){
       String name=areas.optString(shown.get(end).tag,"");
       if(!name.isEmpty()){if(places==null)places=new LinkedHashSet<>();places.add(name);}
      }
      end++;
     }
     String sub=places==null||places.isEmpty()?"":places.iterator().next()+(places.size()>1?" 等"+places.size()+"地":"");
     sections.add(new DayRow(i,end,true,period,sub));i=end;
    }
   }
   if(positionByPhoto.length!=shown.size())positionByPhoto=new int[shown.size()];
   for(DayRow header:sections){
    int section=rows.size();header.header=section;
    if(precision>0)rows.add(header);
    for(int a=header.start;a<header.end;){
     int b=a+Mosaic.count(style,cols,header.end-a);
     if(featuredGrid&&style==Mosaic.GRID&&cols==3&&a==0)b=Math.min(b,2);
     Arrays.fill(positionByPhoto,a,b,rows.size());
     DayRow row=recycled.isEmpty()?new DayRow(a,b,false,header.day,""):recycled.remove(recycled.size()-1);
     row.start=a;row.end=b;row.day=header.day;row.header=section;rows.add(row);a=b;
    }
    positionByPhoto[header.start]=section;
   }
  }
  int photoAt(int row){return rows.isEmpty()?0:rows.get(Math.max(0,Math.min(rows.size()-1,row))).start;}
  int rowAt(int photo){return positionByPhoto.length==0?0:positionByPhoto[Math.max(0,Math.min(photo,positionByPhoto.length-1))];}
  public int getCount(){return rows.size();}
  public Object getItem(int i){return rows.get(i);}
  public long getItemId(int i){return i;}
  public int getViewTypeCount(){return 4;}
  public int getItemViewType(int i){return rows.get(i).heading?0:GridScale.compact(cols)?2:style!=Mosaic.GRID?3:1;}

  // Keep PhotoCell children in reading order for accessibility, drag selection and viewer transitions.
  final class MosaicLine extends LinearLayout{
   final Mosaic.Band band=new Mosaic.Band();
   int start,count,boundStyle,boundColumns,boundWidth;
   MosaicLine(){super(Main.this);setLayoutParams(new AbsListView.LayoutParams(-1,-2));}
   void bind(DayRow r){
    start=r.start;count=r.end-r.start;
    if(getChildCount()>count)removeViews(count,getChildCount()-count);
    boundStyle=style;boundColumns=cols;boundWidth=availableWidth();
    band.arrange(boundStyle,shown,start,count,boundColumns,boundWidth,gap(cols));
    for(int k=0;k<count;k++){
     FrameLayout tile=bindCell(start+k,(FrameLayout)getChildAt(k),band.width[k]);
     if(tile.getParent()==null)addView(tile);
    }
    requestLayout();
   }
   @Override protected void onMeasure(int w,int h){
    int width=MeasureSpec.getSize(w);
    if(width>0&&width!=boundWidth&&start+count<=shown.size()){
     boundWidth=width;
     band.arrange(boundStyle,shown,start,count,boundColumns,width,gap(boundColumns));
    }
    for(int i=0;i<count;i++)getChildAt(i).measure(
     MeasureSpec.makeMeasureSpec(Math.max(1,band.width[i]),MeasureSpec.EXACTLY),
     MeasureSpec.makeMeasureSpec(Math.max(1,band.height[i]),MeasureSpec.EXACTLY));
    setMeasuredDimension(width,band.size);
   }
   @Override protected void onLayout(boolean changed,int l,int t,int r,int b){
    for(int i=0;i<count;i++)getChildAt(i).layout(band.left[i],band.top[i],
      band.left[i]+band.width[i],band.top[i]+band.height[i]);
   }
  }
  // Round only the outside corners of the first/last band of a day.
  // Extend the outline past an internal seam to leave those corners square.
  final class DayOutline extends ViewOutlineProvider{
   final boolean first,last;
   DayOutline(boolean first,boolean last){this.first=first;this.last=last;}
   @Override public void getOutline(View v,Outline out){
    ViewGroup line=(ViewGroup)v;
    int right=0,bottom=0,top=v.getHeight();
    for(int i=0;i<line.getChildCount();i++){
     View tile=line.getChildAt(i);
     top=Math.min(top,tile.getTop());
     right=Math.max(right,tile.getRight());bottom=Math.max(bottom,tile.getBottom());
    }
    int r=Math.min(dp(GridScale.compact(cols)?8:16),Math.min(right,bottom-top)/2);
    if(r<=0){out.setRect(0,0,v.getWidth(),v.getHeight());return;}
    out.setRoundRect(0,first?top:top-r,right,last?bottom:bottom+r,r);
   }
  }
  final DayOutline dayTop=new DayOutline(true,false),dayBottom=new DayOutline(false,true),
    dayBoth=new DayOutline(true,true);
  final View.OnLayoutChangeListener dayLayout=(v,l,t,r,b,ol,ot,or,ob)->v.invalidateOutline();
  void groupCorners(LinearLayout line,int index){
   DayOutline shape=null;
   if(roundGroups&&dayInset()>0){
    boolean first=index==0||rows.get(index-1).heading;
    boolean last=index+1==rows.size()||rows.get(index+1).heading;
    shape=first?(last?dayBoth:dayTop):last?dayBottom:null;
   }
   if(line.getOutlineProvider()!=shape){
    if(shape!=null)line.addOnLayoutChangeListener(dayLayout);
    else line.removeOnLayoutChangeListener(dayLayout);
    line.setOutlineProvider(shape);
   }
   line.setClipToOutline(shape!=null);
   if(shape!=null)line.invalidateOutline();
  }
  // ListView skips disabled positions on keyboard and accessibility jumps.
  // Keep rows positionable. Individual cells handle the actual taps.
  public View getView(int index,View reuse,ViewGroup parent){
   DayRow r=rows.get(index);
   LinearLayout line=(LinearLayout)reuse;
   if(r.heading){
    if(line==null){
     line=row(false);
     TextView date=text("",17,fg,true);date.setSingleLine(true);line.addView(date);
     TextView area=text("",14,muted,false);area.setPadding(dp(10),0,0,0);area.setSingleLine();area.setEllipsize(TextUtils.TruncateAt.END);
     add(line,area,0,-2,1,0);
     TextView count=text("",14,muted,false);count.setSingleLine();line.addView(count);

    }
    if(dayInset()>0){
     boolean dense=GridScale.compact(cols);
     line.setPadding(dp(dense?10:4),dp(index==0?6:15),dp(dense?28:4),dp(10));
    }
    else line.setPadding(dp(12),dp(index==0?6:17),dp(GridScale.compact(cols)?28:12),dp(9));
    TextView date=(TextView)line.getChildAt(0),area=(TextView)line.getChildAt(1);
    date.setTextColor(fg);area.setTextColor(muted);
    date.setText(periodLabel(r.day));date.setTag(r.day);
    area.setText(r.area);
    TextView count=(TextView)line.getChildAt(2);
    count.setTextColor(muted);count.setText((r.end-r.start)+" 项");
    boolean zoom=GridScale.compact(cols);
    line.setOnClickListener(zoom?v->{
     if(!selection.active&&!busy&&r.start<shown.size()){
      int y=Math.max(dp(84),v.getTop()+v.getHeight());
      resizeGrid(cols>=16?10:5,r.start,y);((PinchGrid)grid).hint(r.start);
     }
    }:null);
    line.setClickable(zoom);
    date.setContentDescription(zoom?periodLabel(r.day)+(cols>=16?"，轻点按月显示":"，轻点按日显示"):r.day);
    int h=ViewGroup.LayoutParams.WRAP_CONTENT;
    if(line.getLayoutParams()==null||line.getLayoutParams().height!=h)line.setLayoutParams(new AbsListView.LayoutParams(-1,h));return line;
   }
   boolean compact=GridScale.compact(cols);
   if(style!=Mosaic.GRID){
    MosaicLine band=line instanceof MosaicLine?(MosaicLine)line:new MosaicLine();
    band.bind(r);groupCorners(band,index);return band;
   }
   if(line==null||line instanceof MosaicLine||compact!=(line instanceof MiniStrip))line=compact?new MiniStrip():row(false);
   int width=parent.getWidth()>0?parent.getWidth():getResources().getDisplayMetrics().widthPixels;
   int gap=gap(cols),available=width-grid.getPaddingLeft()-grid.getPaddingRight();
   int size=GridScale.cell(available,gap,cols),spare=available-size*cols-gap*(cols-1);
   boolean featured=featuredGrid&&cols==3&&tab==0;
   int height=size;
   if(featured){coverCell(slotBounds,available,r,0);height=slotBounds.height();}
   if(line.getLayoutParams()==null||line.getLayoutParams().height!=height+gap)
    line.setLayoutParams(new AbsListView.LayoutParams(-1,height+gap));
   int count=r.end-r.start;
   if(line.getChildCount()>count)line.removeViews(count,line.getChildCount()-count);
   for(int k=0;k<count;k++){
    int i=r.start+k;
    // Put rounding remainders in thumbnail widths, never in the seams.
    int margin=k==0?0:gap;
    size=height+((k+1)*spare/cols-k*spare/cols);
    if(compact){
     MiniTile tile=(MiniTile)line.getChildAt(k);
     if(tile==null){
      tile=new MiniTile();
      LinearLayout.LayoutParams lp=new LinearLayout.LayoutParams(size,height);lp.leftMargin=margin;
      line.addView(tile,lp);
     }else{
      LinearLayout.LayoutParams lp=(LinearLayout.LayoutParams)tile.getLayoutParams();
      if(lp.width!=size||lp.height!=height||lp.leftMargin!=margin){
       lp.width=size;lp.height=height;lp.leftMargin=margin;tile.setLayoutParams(lp);
      }
     }
     tile.bind(i);continue;
    }
    if(featured){
     coverCell(slotBounds,available,r,k);size=slotBounds.width();margin=k==0?0:gap;
    }
    FrameLayout c=bindCell(i,(FrameLayout)line.getChildAt(k),size);
    if(c.getParent()==null){
     LinearLayout.LayoutParams lp=new LinearLayout.LayoutParams(size,height);
     lp.leftMargin=margin;line.addView(c,lp);
    }else{
     LinearLayout.LayoutParams lp=(LinearLayout.LayoutParams)c.getLayoutParams();
     if(lp.width!=size||lp.height!=height||lp.leftMargin!=margin){
      lp.width=size;lp.height=height;lp.leftMargin=margin;c.setLayoutParams(lp);
     }
    }
   }
   groupCorners(line,index);
   return line;
  }
  void updateVisible(){updateVisible(false);}
  void updateVisible(boolean selectingOnly){
   for(int j=0;j<grid.getChildCount();j++){
    View v=grid.getChildAt(j);
    if(!(v instanceof LinearLayout))continue;
    LinearLayout line=(LinearLayout)v;
    for(int k=0;k<line.getChildCount();k++){
     View child=line.getChildAt(k);
     if(child instanceof MiniTile){
      MiniTile tile=(MiniTile)child;
      if(!selectingOnly||tile.wasSelecting!=selection.active||tile.isSelected()!=selection.has(((Vault.Item)child.getTag()).tag))tile.mark();
      continue;
     }
     if(child instanceof PhotoCell&&child.getTag() instanceof Vault.Item){
      Vault.Item x=(Vault.Item)child.getTag();
      PhotoCell tile=(PhotoCell)child;
      if(!selectingOnly||tile.bound!=x||tile.check==null||tile.check.getVisibility()!=View.VISIBLE)tile.overlay(x,tile.getWidth());
      else if(tile.isSelected()!=selection.has(x.tag))tile.selectionState(x,true);
     }
    }
   }
  }
  // A photo normally needs only its image. Create overlays on demand and
  // retain them with this recycled cell, never in an activity-wide pool.
  final class PhotoCell extends FrameLayout{
   final Motion.PreviewImage image=new Motion.PreviewImage(Main.this);
   TextView play,keep,check;
   ImageButton star,expand;
   Vault.Item bound;
   int tint,index;
   PhotoCell(){
    super(Main.this);
    image.setScaleType(ImageView.ScaleType.CENTER_CROP);addView(image);
    setOnClickListener(v->{if(current())toggleItem(index);});
    setOnLongClickListener(v->{if(current())((PinchGrid)grid).beginDrag(index);return true;});
   }
   boolean current(){return index<shown.size()&&getTag()==shown.get(index);}
   void style(){
    // Android prefers the innermost rounded clip. Only the date band
    // should clip grouped photos, otherwise its outer corners disappear.
    boolean separate=dayInset()==0;
    if(tint==placeholder&&getClipToOutline()==separate)return;
    tint=placeholder;
    setClipToOutline(separate);
    setBackground(fill(placeholder,separate?1:0));
    if(play!=null)play.setBackground(fill(frost?0x9919191b:aurora?0x99101333:0x990c1614,5));
    if(keep!=null)keep.setBackground(fill(frost?0xe5242327:aurora?0xea4639ae:0xe51d5543,6));
   }
   TextView video(){
    if(play==null){
     play=text("",11,white,true);play.setMaxLines(1);pad(play,5,3);
     play.setBackground(fill(frost?0x9919191b:aurora?0x99101333:0x990c1614,5));
     LayoutParams lp=new LayoutParams(-2,-2,Gravity.BOTTOM|Gravity.RIGHT);lp.setMargins(0,0,dp(5),dp(5));addView(play,1,lp);
    }
    play.setVisibility(VISIBLE);return play;
   }
   void overlay(Vault.Item x,int width){
    boolean heart=favorite(x),select=selection.active;
    boolean showHeart=heart&&!select&&!shielded(x);
    if(showHeart&&star==null){
     star=icon(HEART_BADGE,"已收藏",()->{});star.setClickable(false);star.setFocusable(false);
     star.setScaleType(ImageView.ScaleType.FIT_CENTER);pad(star,3,3);star.setBackground(fill(0xa0181f22,12));
     star.setImportantForAccessibility(View.IMPORTANT_FOR_ACCESSIBILITY_NO);
     LayoutParams fp=new LayoutParams(dp(22),dp(22),Gravity.BOTTOM|Gravity.RIGHT);
     fp.setMargins(0,0,dp(4),dp(4));addView(star,fp);
    }
    if(star!=null){
     LayoutParams fp=(LayoutParams)star.getLayoutParams();
     int gravity=(x.video?Gravity.TOP:Gravity.BOTTOM)|Gravity.RIGHT;
     if(fp.gravity!=gravity){fp.gravity=gravity;fp.setMargins(0,dp(4),dp(4),dp(4));star.setLayoutParams(fp);}
     star.setVisibility(showHeart?VISIBLE:GONE);
    }
    image.setContentDescription(heart?x.name+"，已收藏":x.name);
    boolean showKeep=!shielded(x)&&kept(x)&&!(select?cols>=4:heart&&width<dp(64));
    if(showKeep){
     if(keep==null){
      keep=text("",12,white,true);pad(keep,6,3);keep.setBackground(fill(frost?0xe5242327:aurora?0xea4639ae:0xe51d5543,6));
      LayoutParams kp=new LayoutParams(-2,-2,Gravity.TOP|Gravity.LEFT);kp.setMargins(dp(4),dp(4),0,0);addView(keep,play==null?1:2,kp);
     }
     boolean doc=suspect(x);
     String label=doc?"疑似证件":"保留";
     keep.setContentDescription(label);
     keep.setText(cols>4||keep.getPaint().measureText(label)>width-dp(select||heart?46:18)?(doc?"证":"留"):label);
    }
    if(keep!=null){
     LayoutParams badge=(LayoutParams)keep.getLayoutParams();
     int edge=(select?Gravity.BOTTOM:Gravity.TOP)|Gravity.LEFT;
     if(badge.gravity!=edge){badge.gravity=edge;badge.bottomMargin=dp(4);keep.setLayoutParams(badge);}
     keep.setVisibility(showKeep?VISIBLE:GONE);
    }
    selectionState(x,select);
   }
   // A drag only changes the mark, scale and image opacity. Keep badges,
   // content description and video metadata bound until the next refresh.
   void selectionState(Vault.Item x,boolean select){
    boolean chosen=select&&selection.has(x.tag);
    float scale=chosen?.91f:1f;
    boolean changed=chosen!=isSelected();setSelected(chosen);
    if(bound!=x||!isAttachedToWindow()||!Motion.enabled()){
     animate().cancel();setScaleX(scale);setScaleY(scale);
    }else if(changed){
     animate().cancel();animate().scaleX(scale).scaleY(scale).setDuration(155).setInterpolator(Motion.OUT).start();
    }
    bound=x;image.setAlpha(chosen?.89f:1f);
    if(!select){
     if(check!=null)check.setVisibility(GONE);
     if(expand!=null)expand.setVisibility(GONE);
     return;
    }
    if(expand==null){
     expand=new ImageButton(Main.this);
     expand.setContentDescription("放大查看");
     expand.setImageDrawable(new Ui.Symbol(Main.this,"previewPhoto",18,Color.WHITE));
     expand.setScaleType(ImageView.ScaleType.CENTER);
     expand.setBackground(new android.graphics.drawable.InsetDrawable(fill(0x99000000,20),dp(5)));
     expand.setPadding(0,0,0,0);
     expand.setOnClickListener(v->{if(selection.active&&current())show(index);});
     LayoutParams target=new LayoutParams(dp(34),dp(34),Gravity.TOP|Gravity.RIGHT);
     addView(expand,target);
    }
    expand.setVisibility(VISIBLE);
    if(check==null){
     check=text("",16,white,true);check.setGravity(Gravity.CENTER);
     check.setTextSize(TypedValue.COMPLEX_UNIT_DIP,15);
     LayoutParams cp=new LayoutParams(dp(22),dp(22),Gravity.TOP|Gravity.LEFT);cp.setMargins(dp(5),dp(5),0,0);addView(check,cp);
     check.setBackground(fill(0x60000000,24));
    }
    check.setVisibility(VISIBLE);check.setTextColor(accentInk);
    String tick=chosen?"✓":"";
    if(!tick.contentEquals(check.getText()))check.setText(tick);
    GradientDrawable circle=(GradientDrawable)check.getBackground();
    circle.setColor(chosen?green:0x60000000);circle.setStroke(dp(2),white);
    check.setContentDescription(chosen?"已选":"未选");
   }
  }
  FrameLayout bindCell(int i,FrameLayout old,int size){
   PhotoCell cell=old instanceof PhotoCell?(PhotoCell)old:new PhotoCell();
   cell.style();cell.index=i;
   if(cell.getTag()!=shown.get(i))Motion.resetCell(cell);
   Vault.Item x=shown.get(i);Motion.PreviewImage iv=cell.image;
   if(iv.cold!=null)iv.cold.cancel();
   iv.setTag(x.key());
   iv.setScaleType(fitTiles?ImageView.ScaleType.FIT_CENTER:ImageView.ScaleType.CENTER_CROP);
   if(!x.video&&cell.play!=null)cell.play.setVisibility(View.GONE);
   if(x.video){
    TextView badge=cell.video();

    int t=x.seconds;
    String duration=t<=0?"视频":(t>=3600?t/3600+":":"")+String.format(Locale.ROOT,"%02d:%02d",t/60%60,t%60);
    int available=size-badge.getPaddingLeft()-badge.getPaddingRight()-dp(6);
    String label=cols>4?duration:"▶ "+duration;
    if(badge.getPaint().measureText(label)>available)label=duration;
    if(badge.getPaint().measureText(label)>available)label="▶";
    badge.setText(label);badge.setContentDescription("视频 "+duration);
   }
   cell.setAlpha(1f);cell.setTag(x);cell.overlay(x,size);guard(iv,x);
   Bitmap thumb=cache.get(x.key());
   Bitmap initial=thumb==null?fallback(x.key()):thumb;
   // GridView can rebind a visible row with the exact same preview.
   // Keep metadata and the privacy guard fresh, skip only the bitmap reset.
   Drawable boundImage=iv.getDrawable();
   if(initial==null?boundImage!=null:!(boundImage instanceof android.graphics.drawable.BitmapDrawable)
     ||((android.graphics.drawable.BitmapDrawable)boundImage).getBitmap()!=initial)iv.setImageBitmap(initial);
   if(thumb==null){
    if(initial==null&&!grid.isPressed())iv.cold=skeletons.offer(iv,green);
    requestPreview(x,false,()->x.key().equals(iv.getTag())&&!GridScale.compact(cols),b->iv.arrived(b,!skeletons.scrolling));
   }
   return cell;
  }
 }
 void pick(){
  if(busy){toast("正在同步，请稍候");return;}
  Intent i=new Intent(Intent.ACTION_OPEN_DOCUMENT).setType("*/*").addCategory(Intent.CATEGORY_OPENABLE);
  i.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION|Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION);
  i.putExtra("android.provider.extra.INITIAL_URI",Uri.parse("content://com.android.externalstorage.documents/document/primary%3ADownload"));
  startActivityForResult(i,12);
 }
 protected void onActivityResult(int req,int result,Intent data){
  super.onActivityResult(req,result,data);
  if(req==AppUpdate.SETTINGS){
   if(getPackageManager().canRequestPackageInstalls())updater.installPrompt();
   else toast("未开启安装权限，可以稍后再试");
   return;
  }
  if(req==84){vault.pref.edit().remove("report14").apply();toast(result==RESULT_OK?"系统已处理回收站请求":"已取消，请重新检查");return;}
  if(req==83){
   vault.pref.edit().remove("report14").apply();
   note(result==RESULT_OK?"系统已处理删除请求。请重新检查剩余原件。":"系统未确认删除，请重新检查。");
   return;
  }
  if(req!=12||result!=RESULT_OK||data==null||data.getData()==null)return;
  Uri u=data.getData();busy=true;note("正在读取离线包…");
  jobs.execute(()->{try{
   getContentResolver().takePersistableUriPermission(u,Intent.FLAG_GRANT_READ_URI_PERMISSION);
   vault.open(u);
   ui(()->{reloadPreviews();note("");toast("离线预览已就绪。请保留下载目录中的预览包。");});
  }catch(Exception e){ui(()->note("打开失败："+reason(e)));}finally{ui(()->{busy=false;if(!foreground)vault.tunnel.stop();});}});
 }
 Motion.Counter counter(String value,int size,int color,boolean bold){
  Motion.Counter c=new Motion.Counter(this);c.setText(value);c.setTextSize(size);c.setTextColor(color);
  if(bold)c.setTypeface(Typeface.DEFAULT_BOLD);return c;
 }
 void synced(View surface){
  if(!foreground||!Motion.enabled())return;
  if(surface==head&&aurora&&light!=null)light.flash();
  else Aurora.success(surface,green);
 }
 boolean taskExpanded;
 String taskLabel="";
 void note(String s){
  boolean open=progress.getVisibility()==View.VISIBLE;
  taskLabel=s;
  if(s.isEmpty()){
   taskExpanded=false;progress.setVisibility(View.GONE);
   ((Motion.Task)progress).reset();return;
  }
  ((Motion.Task)progress).present(s,taskExpanded);
  progress.setVisibility(View.VISIBLE);
  if(!open)Motion.rise(progress,dp(6),170);
 }
 volatile boolean foreground=false; boolean checking=false;
 int routeFailures;
 android.net.ConnectivityManager cm;
 android.net.ConnectivityManager.NetworkCallback callback;
 final Runnable reconnect=()->{if(foreground&&!busy&&!vault.token().isEmpty())checkOnline();};
 void scheduleReconnect(){handler.removeCallbacks(reconnect);handler.postDelayed(reconnect,900);}
 String dayLabel(String day){
  try{
   java.time.LocalDate d=java.time.LocalDate.parse(day),now=java.time.LocalDate.now();
   return d.equals(now)?"今天":d.equals(now.minusDays(1))?"昨天":d.getYear()+"年"+d.getMonthValue()+"月"+d.getDayOfMonth()+"日";
  }catch(Exception e){return day;}
 }
 final Runnable dayTick=this::updateDay;
 final BroadcastReceiver clockChange=new BroadcastReceiver(){
  public void onReceive(Context c,Intent i){updateDay();}
 };
 void updateDay(){
  handler.removeCallbacks(dayTick);
  if(!foreground||grid==null)return;
  for(int j=0;j<grid.getChildCount();j++){
   View child=grid.getChildAt(j);
   if(!(child instanceof LinearLayout))continue;
   View v=((LinearLayout)child).getChildAt(0);
   if(v instanceof TextView&&v.getTag() instanceof String)
    {
     TextView date=(TextView)v;String label=periodLabel((String)date.getTag());
     if(!label.contentEquals(date.getText())){
      date.setText(label);
      TextView area=(TextView)((LinearLayout)child).getChildAt(1);
      area.setMaxWidth(Math.max(dp(40),grid.getWidth()-dp(50)-(int)date.getPaint().measureText(label)));
     }
    }
  }
  pinnedIndex=-1;pinDay();
  java.time.ZonedDateTime now=java.time.ZonedDateTime.now();
  long wait=java.time.Duration.between(now,now.toLocalDate().plusDays(1).atStartOfDay(now.getZone())).toMillis();
  handler.postDelayed(dayTick,Math.max(100,wait+100));
 }
 final Runnable checkAppearance=new Runnable(){
  public void run(){
   if(isFinishing()||isDestroyed())return;
   boolean dark=darkNow();
   if(viewer!=null&&viewer.isShowing()){
    // Keep the same Surface, playback position, mute state and image zoom.
    if(dark!=night){boolean reopen=infoShade!=null;endInfo();palette();styleViewer();if(reopen)showInfo();}
    return;
   }
   if(dark==galleryNight){if(night!=dark)palette();return;}
   if(busy){handler.postDelayed(this,750);return;}
   if(deck.slot==4&&deck.detail<0&&sectionDialog==null&&!selection.active&&guide==null)switchSkin(appearance);
   else recreate();
  }
 };
 @Override public void onConfigurationChanged(Configuration cfg){
  super.onConfigurationChanged(cfg);
  boolean changed=wideGrid!=shortWide();
  if(darkNow()!=night)releaseCards();
  boolean picker=changed&&activeCard!=null&&activeCard==gridChoices;
  if(picker)activeCard.dismiss();
  if(changed)gridChoices=null;
  handler.removeCallbacks(checkAppearance);
  handler.post(checkAppearance);
  if(filters!=null&&find!=null){
   if(changed){
    GridAnchor saved=deck.mainGrid()?gridAnchor():null;
    wideGrid=shortWide();
    PinchGrid list=(PinchGrid)grid;
    list.endDrag(false);list.resetZoom();
    cols=preferredColumns();colButton.setText(cols+" 列");
    colButton.setContentDescription(GridScale.title(cols)+"，调整网格");
    pinnedIndex=-1;adapter.rebuild();adapter.notifyDataSetChanged();
    if(saved!=null){
     List<Vault.Item> source=shown;
     grid.getViewTreeObserver().addOnPreDrawListener(new ViewTreeObserver.OnPreDrawListener(){
      public boolean onPreDraw(){
       list.getViewTreeObserver().removeOnPreDrawListener(this);
       if(source==shown&&deck.mainGrid())restoreAnchor(saved,true);
       return true;
      }
     });
    }else if(deck.mainGrid())grid.setSelectionFromTop(0,0);
    for(View page:deck.pages)if(page!=null){
     TextView title=page.findViewWithTag("pageTitle");
     if(title!=null)title.setTextSize(headerSize());
    }
    if(picker)grid.post(()->{if(!isFinishing()&&!isDestroyed()&&activeCard==null)columnPicker();});
   }
   alignSearch();renderedTab=-1;nav();
  }
  if(viewerBody!=null&&sequence!=null){
   if(changed&&movement.menu!=null)movement.dismiss(null);
   arrangeViewerActions();refreshFilm();updateViewerDate();
   if(infoShade!=null){
    FrameLayout shade=infoShade;
    viewerBody.post(()->{if(infoShade==shade&&viewer!=null){endInfo();showInfo();}});
   }
  }
 }
 protected void onResume(){
  super.onResume();updateDay();if(updater!=null)updater.schedule();
  if(deck!=null&&deck.slot==HomeSwipe.AI&&deck.assistant!=null)deck.assistant.resumeTools();
 }
 protected void onStart(){
  super.onStart();autoAttempted=false;routeFailures=0;foreground=true;pausedPreviews=false;
  requestTiny();pumpPreviews();
  IntentFilter clock=new IntentFilter(Intent.ACTION_DATE_CHANGED);
  clock.addAction(Intent.ACTION_TIME_CHANGED);clock.addAction(Intent.ACTION_TIMEZONE_CHANGED);
  registerReceiver(clockChange,clock);
  if(vault==null)return;
  cm=(android.net.ConnectivityManager)getSystemService(CONNECTIVITY_SERVICE);
  callback=new android.net.ConnectivityManager.NetworkCallback(){
   public void onLinkPropertiesChanged(android.net.Network network,android.net.LinkProperties p){ui(()->scheduleReconnect());}
   public void onLost(android.net.Network network){ui(()->{online=false;deck.invalidatePage(4);scheduleReconnect();});}
  };
  try{cm.registerDefaultNetworkCallback(callback);}catch(Exception ignored){}
  scheduleReconnect();
 }
 void checkOnline(){
  if(checking||!foreground||busy||vault.wake.disconnected||vault.token().isEmpty())return;
  checking=true;handler.removeCallbacks(reconnect);
  jobs.execute(()->{
   boolean good=false;
   try{vault.autoConnect();good=true;}catch(Exception ignored){}
   if(good)try{String old=docs.toString();updateDocs(true);if(!old.equals(docs.toString()))ui(()->{deck.invalidatePage(1);if(selection.active)refreshSelection();else if(tab>=5)filter();else adapter.updateVisible();});}catch(Exception ignored){}
   if(good)new Books(this).refresh(null);
   if(good)try{loadAreas(true);}catch(Exception ignored){}
   if(good)try{loadPeople(vault.people());}catch(Exception ignored){}
   final boolean ok=good;
   ui(()->{
    checking=false;
    if(!foreground){vault.tunnel.stop();return;}
    if(online!=ok){
     online=ok;deck.invalidatePage(4);
     if(ok&&deck.slot==HomeSwipe.AI&&deck.assistant!=null)deck.assistant.activate();
    }
    if(!ok){handler.removeCallbacks(reconnect);handler.postDelayed(reconnect,++routeFailures==1?2500:25000);}
    else routeFailures=0;
    if(!autoAttempted&&!vault.wake.disconnected&&vault.pref.getBoolean("wifi.auto",false)){
     Wireless task=new Wireless(this);
     if(task.wifi()){autoAttempted=true;task.schedule(true);}
    }
   });
  });
 }


 void connectDialog(){
  if(busy){toast("正在处理，请稍候");return;}
  Dialog d=sectionDialog(3);
  d.setContentView(connectionPage(d));d.show();
 }
 ScrollView connectionPage(Dialog d){
  boolean paired=!vault.token().isEmpty();
  ScrollView scroll=new ScrollView(this);pageSurface(scroll);
  LinearLayout body=row(true);pad(body,16,0);scroll.addView(body);
  scroll.setFillViewport(true);
  body.setPadding(dp(22),dp(12),dp(22),dp(20));
  LinearLayout header=row(false);header.setGravity(Gravity.CENTER_VERTICAL);body.addView(header);
  TextView back=button("",false,d::dismiss);back.setContentDescription("返回");Ui.symbol(this,back,"back");
  header.addView(back,dp(46),dp(50));
  TextView title=text("连接电脑",21,fg,true);header.addView(title,new LinearLayout.LayoutParams(0,-2,1));
  TextView options=headerIcon("more","更多连接选项",()->{});header.addView(options,dp(44),dp(50));
  LinearLayout hero=row(true);hero.setBackground(Ui.panel(this,24));pad(hero,20,18);
  TextView networkLabel=text(online?(Tunnel.overlay(vault.address())?"Tailscale":"局域网"):paired?"已配对":"未配对",14,muted,false);
  LinearLayout stateRow=row(false);stateRow.setGravity(Gravity.CENTER_VERTICAL);
  stateRow.addView(text("我的电脑",16,fg,true),new LinearLayout.LayoutParams(0,-2,1));
  stateRow.addView(networkLabel);hero.addView(stateRow);
  Motion.Signal signal=new Motion.Signal(this);signal.stage(online?2:0);hero.addView(signal,-1,dp(72));
  TextView state=text(online?"电脑已连接":paired?"等待连接":"首次连接",21,fg,true);
  TextView hint=counter(online?"可查看原图、播放视频":paired?"请连接同一网络":"在电脑相册打开「连接手机」",15,muted,false);
  state.setGravity(Gravity.CENTER);hint.setGravity(Gravity.CENTER);hint.setLineSpacing(dp(3),1);pad(hint,0,9);
  hero.addView(state);hero.addView(hint);
  Motion.Queue queue=new Motion.Queue(this);hero.addView(queue,-1,-2);
  if(online)queue.stage("已连接","待更新");
  LinearLayout.LayoutParams heroSpace=new LinearLayout.LayoutParams(-1,-2);
  heroSpace.topMargin=dp(12);heroSpace.bottomMargin=dp(8);body.addView(hero,heroSpace);
  body.addView(queue.steps);queue.steps.setVisibility(paired||online?View.VISIBLE:View.GONE);
  TextView usb=button("用数据线导入原件",false,()->{});usb.setGravity(Gravity.START|Gravity.CENTER_VERTICAL);
  usb.setBackground(null);usb.setTextColor(muted);pad(usb,4,16);Ui.end(this,usb,"next");body.addView(usb);
  TextView tips=text("在电脑「连接手机 → 数据线同步」开始。手机中的原件会保留。",15,muted,false);
  tips.setLineSpacing(dp(4),1);pad(tips,4,10);tips.setVisibility(View.GONE);body.addView(tips);
  usb.setOnClickListener(v->{boolean show=tips.getVisibility()!=View.VISIBLE;tips.setVisibility(show?View.VISIBLE:View.GONE);Ui.end(this,usb,show?"down":"next");});
  LinearLayout extras=row(true);extras.setVisibility(View.GONE);body.addView(extras);
  options.setOnClickListener(v->{if(!busy)extras.setVisibility(extras.getVisibility()==View.VISIBLE?View.GONE:View.VISIBLE);});
  TextView recent=button("最近连接",false,()->{});
  Runnable refreshRecent=()->{
   String last=vault.address();
   recent.setVisibility(vault.token().isEmpty()||vault.recentAddresses().isEmpty()?View.GONE:View.VISIBLE);
   recent.setText("最近连接    "+(Tunnel.overlay(last)?"Tailscale":"局域网"));
  };
  refreshRecent.run();
  LinearLayout.LayoutParams recentSpace=new LinearLayout.LayoutParams(-1,lineHeight(48,15,20));
  recentSpace.topMargin=dp(10);extras.addView(recent,recentSpace);
  LinearLayout settings=row(true);
  TextView more=button(paired?"更换电脑或网络":"填写配对信息",false,()->{});
  LinearLayout form=section(settings,"电脑网络");
  pad(form,12,12);
  EditText ip=new EditText(this);ip.setHint("电脑地址");ip.setSingleLine(true);ip.setText(vault.address());
  ip.setInputType(InputType.TYPE_CLASS_PHONE);styleInput(ip,"电脑地址");form.addView(ip,new LinearLayout.LayoutParams(-1,-2));
  EditText pin=new EditText(this);pin.setHint(paired?"配对码（已配对可留空）":"电脑上显示的 8 位码");
  pin.setSingleLine(true);pin.setInputType(InputType.TYPE_CLASS_NUMBER|InputType.TYPE_NUMBER_VARIATION_PASSWORD);
  pin.setFilters(new InputFilter[]{new InputFilter.LengthFilter(8)});styleInput(pin,paired?"配对码（可留空）":"8 位配对码");
  LinearLayout.LayoutParams codeSpace=new LinearLayout.LayoutParams(-1,-2);
  codeSpace.topMargin=dp(10);form.addView(pin,codeSpace);
  String localIp=Tunnel.wifi();
  TextView wifi=text("",15,muted,false);
  TextView route=button("",false,()->{});
  Runnable addressHint=()->{
   boolean remote=Tunnel.overlay(ip.getText().toString().trim());
   String other=vault.savedAddress(!remote);
   route.setText(remote?"切回局域网":"使用上次的 Tailscale 地址");
   route.setVisibility(other.isEmpty()?View.GONE:View.VISIBLE);
   wifi.setText(remote?"两端需接入同一 Tailscale 网络。查看原图和更新预览会消耗流量。":
    (localIp.isEmpty()?"局域网浏览请连接 Wi-Fi。":"本机地址  "+localIp+"\n")+"异地浏览请填电脑的 Tailscale 地址。");
  };
  route.setOnClickListener(v->{
   String other=vault.savedAddress(!Tunnel.overlay(ip.getText().toString().trim()));
   if(!other.isEmpty()){ip.setText(other);ip.setSelection(other.length());pin.setText("");}
  });
  ip.addTextChangedListener(new android.text.TextWatcher(){
   public void beforeTextChanged(CharSequence s,int start,int count,int after){}
   public void onTextChanged(CharSequence s,int start,int before,int count){}
   public void afterTextChanged(android.text.Editable s){addressHint.run();}
  });
  addressHint.run();
  wifi.setPadding(dp(4),dp(12),0,dp(6));form.addView(wifi);
  form.addView(route,new LinearLayout.LayoutParams(-1,lineHeight(48,15,20)));
  settings.setVisibility(paired?View.GONE:View.VISIBLE);body.addView(settings);
  body.addView(new View(this),new LinearLayout.LayoutParams(-1,0,1));
  java.util.concurrent.atomic.AtomicBoolean pause=new java.util.concurrent.atomic.AtomicBoolean();
  boolean[] running={false};
  LinearLayout actions=row(true);actions.setPadding(0,dp(16),0,0);body.addView(actions);
  TextView main=button(paired?"更新离线预览":"配对并同步",true,()->{});
  TextView retry=button(online?"检查连接":"重新连接",false,()->{});
  boolean[] picked={false};
  recent.setOnClickListener(view->{
   if(busy)return;
   List<String> hosts=vault.recentAddresses();
   String[] labels=new String[hosts.size()];
   for(int i=0;i<hosts.size();i++){
    String value=hosts.get(i);
    labels[i]=(Tunnel.overlay(value)?"Tailscale":"局域网")+"   "+value;
   }
   new Prompt(this).setTitle("最近连接").setSingleChoiceItems(labels,hosts.indexOf(vault.address()),(dialog,index)->{
    dialog.dismiss();
    if(busy||!d.isShowing())return;
    ip.setText(hosts.get(index));pin.setText("");
    picked[0]=true;retry.performClick();picked[0]=false;
   }).setNegativeButton("取消",null).show();
  });
  int actionHeight=lineHeight(52,15,22);
  for(TextView task:new TextView[]{main,retry,more}){
   LinearLayout.LayoutParams actionSpace=new LinearLayout.LayoutParams(-1,actionHeight);
   actionSpace.bottomMargin=dp(6);
   if(task==main)task.setBackground(fill(green,28));
   if(task==retry)task.setBackground(null);
   (task==more?extras:actions).addView(task,actionSpace);
  }
  retry.setVisibility(paired?View.VISIBLE:View.GONE);
  more.setVisibility(paired?View.VISIBLE:View.GONE);
  more.setOnClickListener(v->{
   boolean open=settings.getVisibility()!=View.VISIBLE;
   settings.setVisibility(open?View.VISIBLE:View.GONE);more.setText(open?"收起设置":"更换电脑或网络");
   if(!open){ip.setText(vault.address());pin.setText("");}
   else addressHint.run();
  });
  if(paired){
   LinearLayout wake=section(extras,"手机唤起");
   TextView explanation=text("本机编号  "+Wake.label(vault.token())+"\n电脑开启待命后，查看原图时自动连接。外出时两端需连接 Tailscale，流量仅限读取。",15,fg,false);
   pad(explanation,16,12);wake.addView(explanation);
   TextView disconnect=button("断开连接",false,()->{
    if(busy||checking){toast("请等待当前操作结束");return;}
    busy=true;handler.removeCallbacks(reconnect);
    jobs.execute(()->{
     try{new Wireless(this).send(vault.address(),"wake/close",new JSONObject());}catch(Exception ignored){}
     vault.wake.reset();vault.tunnel.stop();
     ui(()->{busy=false;online=false;deck.invalidatePage(4);signal.stage(0);queue.reset();networkLabel.setText("已断开");state.setText("已断开");hint.setText("离线预览仍可用，查看原图时重新连接。");});
    });
   });
   wake.addView(disconnect,new LinearLayout.LayoutParams(-1,actionHeight));
  }
  for(TextView btn:new TextView[]{main,retry}){
   final boolean sync=btn==main;
   btn.setOnClickListener(v->{
    if(sync&&running[0]){
     pause.set(true);main.setEnabled(false);main.setText("正在暂停…");return;
    }
    if(busy)return;
    boolean automatic=!picked[0]&&settings.getVisibility()!=View.VISIBLE&&!vault.token().isEmpty();
    String host=automatic?vault.address():ip.getText().toString().trim(),code=automatic?"":pin.getText().toString().trim();
    if(!android.util.Patterns.IP_ADDRESS.matcher(host).matches()||host.contains(":")){ip.setError("请填写电脑上的 IPv4 地址");return;}
    if((vault.token().isEmpty()||!code.isEmpty())&&code.length()!=8){pin.setError("请输入 8 位配对码");return;}
    busy=true;pause.set(false);vault.wake.disconnected=false;
    queue.steps.setVisibility(View.VISIBLE);queue.reset();signal.stage(1);state.setText("正在连接");networkLabel.setText("连接中");
    Motion.rise(state,dp(6),220);hint.setText("请保持电脑相册开启或待命");
    extras.setVisibility(View.GONE);main.setEnabled(false);retry.setEnabled(false);more.setEnabled(false);
    ip.setEnabled(false);pin.setEnabled(false);route.setEnabled(false);recent.setEnabled(false);
    jobs.execute(()->{
     boolean connected=false;
     try{
      String network;
      if(automatic)network=vault.autoConnect(true);
      else{vault.connect(host,code);network=Tunnel.overlay(host)?"Tailscale":"局域网";}
      connected=true;
     ui(()->{networkLabel.setText(network);signal.stage(2);state.setText("正在同步相册");queue.stage("进行中","等待");hint.setText("核对相册列表");});
      new Books(this).refresh(null);
      ui(()->{online=true;ip.setText(vault.address());pin.setText("");signal.stage(2);Motion.capsule(state,sync?"正在更新预览":"电脑已连接",220);hint.setText(sync?"正在核对离线预览":"可查看原图、播放视频");
      queue.stage("已完成",sync?"正在核对":"待更新");
      if(sync){running[0]=true;main.setEnabled(true);}
       settings.setVisibility(View.GONE);more.setVisibility(View.VISIBLE);more.setText("更换电脑或网络");main.setText(sync?"暂停更新":"更新离线预览");retry.setText("检查连接");});
      if(sync){
       int count=vault.sync((a,b)->{
        if(pause.get())throw new java.util.concurrent.CancellationException();
        ui(()->{
        ((Motion.Counter)hint).update(a+" / "+b+" 张");
        if(a>=b){running[0]=false;main.setEnabled(false);main.setText("正在核对…");}
        queue.render(a,b);
       });});
       try{updateDocs(true);}catch(Exception ignored){}
       try{loadPeople(vault.people());}catch(Exception ignored){}
       try{loadAreas(true);}catch(Exception ignored){}
       ui(()->{queue.render(count,count);queue.stage("已完成","已完成");state.setText("预览已更新");reloadPreviews();note("");synced((View)hint.getParent());hint.setText("已核对 "+vault.list.size()+" 项，补齐 "+count+" 项预览。");});
      }
     }catch(java.util.concurrent.CancellationException paused){
      ui(()->{state.setText("已暂停");hint.setText("已下载的预览会保留");queue.stage("已完成","已暂停");});
     }catch(Exception e){
      final boolean linked=connected;
      boolean routeFailed=Tunnel.overlay(host)&&(e instanceof SocketTimeoutException||e instanceof SocketException);
      ui(()->{
       if(!linked&&settings.getVisibility()!=View.VISIBLE)ip.setText(vault.address());
       online=linked;signal.stage(linked?2:0);networkLabel.setText(linked?"已连接":"未连接");queue.stage(linked&&"已完成".contentEquals(queue.albums.getText())?"已完成":"未完成",linked?"未完成":"等待连接");state.setText(linked?"预览同步未完成":"暂时连不上电脑");
       hint.setText(automatic&&!linked&&(e instanceof SocketException||e instanceof SocketTimeoutException)?"请确认电脑已开启只读连接。异地时请检查手机 Tailscale 是否已连接。":routeFailed?"请确认两端的 Tailscale 已连接，电脑已开启异地只读连接，并核对地址。":reason(e));});
     }finally{ui(()->{busy=false;running[0]=false;
      main.setText(vault.token().isEmpty()?"配对并同步":pause.get()?"继续更新":"更新离线预览");main.setEnabled(true);retry.setEnabled(true);more.setEnabled(true);
      ip.setEnabled(true);pin.setEnabled(true);route.setEnabled(true);recent.setEnabled(true);refreshRecent.run();if(!foreground)vault.tunnel.stop();});}
    });
   });
  }
  return scroll;
 }
 Dialog viewer;
 TextView action,details,viewerDate,elapsed;
 ViewerHint status;
 ImageButton audio,pause;
 LinearLayout viewerDock;
 ImageButton backButton,infoButton,filmButton,firstFrame;
 boolean filmOpen;
 String actionSymbol;
 TextView totalTime;
 FrameLayout viewerBody;
 LinearLayout controls,viewerTop,viewerBottom,viewerTitle,film,viewerNav;
 TextView enhanceButton,viewerMore;
 ColorDrawable viewerBackdrop;
 boolean chromeHidden;
 float reveal;
 View returningTile;
 volatile int filmGeneration;
 final int BACK=0,INFO=1,HEART_BADGE=5;
 ImageButton icon(int type,String label,Runnable task){
  ImageButton b=new ImageButton(this);
  b.setContentDescription(label);b.setOnClickListener(v->task.run());b.setPadding(0,0,0,0);
  if(type==BACK){b.setImageDrawable(new Ui.Symbol(this,"back",22,fg));return b;}
  b.setImageDrawable(new Drawable(){
   final Paint p=new Paint(Paint.ANTI_ALIAS_FLAG);
   final Path path=new Path();
   public int getIntrinsicWidth(){return dp(25);}
   public int getIntrinsicHeight(){return dp(25);}
   public void draw(Canvas c){
    c.save();c.translate(getBounds().left,getBounds().top);
    c.scale(getBounds().width()/24f,getBounds().height()/24f);
    p.setStyle(Paint.Style.STROKE);p.setColor(type==HEART&&b==heartButton?fg:green);p.setStrokeWidth(1.8f);
    p.setStrokeCap(Paint.Cap.ROUND);p.setStrokeJoin(Paint.Join.ROUND);
    if(type==HEART||type==HEART_BADGE){
     path.reset();path.moveTo(12,20.3f);
     path.cubicTo(9,17.6f,2.8f,13.2f,2.8f,8.6f);
     path.cubicTo(2.8f,3.7f,8.5f,1.7f,12,6.2f);
     path.cubicTo(15.5f,1.7f,21.2f,3.7f,21.2f,8.6f);
     path.cubicTo(21.2f,13.2f,15,17.6f,12,20.3f);path.close();
     // A recycled row propagates its selection state. A favourite badge is always filled.
     if(type==HEART_BADGE||b.isSelected()){
      p.setStyle(Paint.Style.FILL_AND_STROKE);
      p.setColor(type==HEART_BADGE?white:night?0xffff91a2:0xffcc375a);
     }
     c.drawPath(path,p);
    }else if(type==INFO){
     c.drawCircle(12,12,8.7f,p);c.drawLine(12,11,12,16,p);
     p.setStrokeWidth(2.5f);c.drawPoint(12,7.8f,p);
    }
    c.restore();
   }
   public void setAlpha(int a){p.setAlpha(a);}
   public void setColorFilter(ColorFilter filter){p.setColorFilter(filter);}
   public int getOpacity(){return PixelFormat.TRANSLUCENT;}
  });
  return b;
 }
 void viewerAction(String label,String symbol){
  action.setText(label);
  if(!symbol.equals(actionSymbol)){
   actionSymbol=symbol;
   action.setCompoundDrawablesRelative(new Ui.Symbol(this,symbol,18,aurora?white:accentInk),null,null,null);
  }
 }
 void soundState(boolean audible){
  audio.setSelected(audible);
  audio.setContentDescription(audible?"静音":"开启声音");
  audio.setTooltipText(audio.getContentDescription());
  audio.setImageDrawable(new Ui.Symbol(this,audible?"speaker":"muted",22,headerInk(false)));
 }
 void playbackState(String label,boolean playing){
  pause.setContentDescription(label);pause.setTooltipText(label);
  playShape.set(playing,playShape.fraction);
 }
 Drawable viewerPrimary(){
  if(aurora)return Aurora.button(dp(26));
  return new RippleDrawable(android.content.res.ColorStateList.valueOf((accentInk&0xffffff)|0x24000000),fill(green,26),fill(white,26));
 }
 void filmStyle(){
  boolean open=filmOpen&&film.getVisibility()==View.VISIBLE;
  filmButton.setSelected(open);
  filmButton.setContentDescription(open?"收起底片":"展开底片");
  filmButton.setTooltipText(filmButton.getContentDescription());
  filmButton.setImageDrawable(new Ui.Symbol(this,"filmStrip",22,open?green:fg));
  filmButton.setBackground(touchSurface(open?Ui.tint(this,26):Color.TRANSPARENT,24));
 }
 void toggleFilm(){
  if(sequence==null||sequence.size()<2||stage==null||!stage.idle())return;
  filmOpen=!filmOpen;refreshFilm();
  if(filmOpen&&motionEnabled())Motion.rise(film,dp(8),145);
 }
 void styleViewer(){
  viewerBackdrop.setColor(bg);
  viewerDate.setTextColor(fg);details.setTextColor(muted);status.style();
  // A single fading wash keeps bare icons legible over light and dark photos.
  GradientDrawable wash=new GradientDrawable(GradientDrawable.Orientation.TOP_BOTTOM,
    new int[]{(bg&0xffffff)|0xe6000000,(bg&0xffffff)|0xc9000000,bg&0xffffff});
  viewerTop.setBackground(wash);
  viewerTitle.setBackground(null);
  int base=bg&0xffffff;
  viewerBottom.setBackground(new GradientDrawable(GradientDrawable.Orientation.BOTTOM_TOP,
    new int[]{base|0xfa000000,base|0xf5000000,base|0xe9000000,base|0x88000000,base}){
   @Override public void draw(Canvas canvas){
    // Ease the wash back down with the hint, without relayout during the fade.
    if(status==null||status.getVisibility()!=View.VISIBLE||status.getAlpha()==1f){super.draw(canvas);return;}
    int h=getBounds().height();
    if(h<=0)return;
    int save=canvas.save();
    canvas.scale(1,1-status.getHeight()*(1-status.getAlpha())/h,0,h);
    super.draw(canvas);canvas.restoreToCount(save);
   }
  });
  action.setBackground(viewerPrimary());
  action.setTextColor(aurora?white:accentInk);
  // Symbol draws its own strokes, so refresh the icon as well as the text on theme changes.
  if(actionSymbol!=null)action.setCompoundDrawablesRelative(new Ui.Symbol(this,actionSymbol,18,aurora?white:accentInk),null,null,null);
  if(viewerPick!=null)syncViewerPick();
  for(ImageButton b:new ImageButton[]{backButton,infoButton}){
   b.setTooltipText(b.getContentDescription());
   b.setBackground(touchSurface(Color.TRANSPARENT,24));
   b.setImageTintList(android.content.res.ColorStateList.valueOf(headerInk(false)));
  }
  enhanceButton.setCompoundDrawableTintList(android.content.res.ColorStateList.valueOf(green));
  viewerMore.setCompoundDrawableTintList(android.content.res.ColorStateList.valueOf(headerInk(false)));
  heartButton.setBackground(touchSurface(Color.TRANSPARENT,24));heartButton.invalidate();
  filmStyle();
  if(film.getChildCount()>0)((FilmStrip)film).highlight();
  if(controls!=null){
   pause.setBackground(viewerPrimary());playShape.invalidateSelf();
   audio.setBackground(touchSurface(Color.TRANSPARENT,24));soundState(audio.isSelected());
   firstFrame.setImageDrawable(new Ui.Symbol(this,"still",22,fg));
   firstFrame.setBackground(touchSurface(Color.TRANSPARENT,24));
   elapsed.setTextColor(muted);totalTime.setTextColor(muted);
   android.content.res.ColorStateList tint=android.content.res.ColorStateList.valueOf(green);
   timeline.setThumbTintList(tint);timeline.setProgressTintList(tint);
   timeline.setProgressBackgroundTintList(android.content.res.ColorStateList.valueOf(line));
  }
  Window w=viewer==null?null:viewer.getWindow();
  if(w!=null){
   w.setStatusBarColor(bg);w.setNavigationBarColor(bg);
   View decor=w.getDecorView();
   int flags=View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR|View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR;
   int old=decor.getSystemUiVisibility();
   decor.setSystemUiVisibility(night?old&~flags:old|flags);
  }
  backdrop(reveal);
 }
 void backdrop(float fraction){
  reveal=PhotoMotion.clamp(fraction,0,1);
  // The real grid stays behind the translucent dialog. Avoid a second copy
  // of the same image appearing in the destination during the gesture.
  if(reveal>0&&returningTile==null){
   returningTile=gridCell();
   if(returningTile!=null){returningTile.setAlpha(0);if(returningTile instanceof MiniTile)((MiniTile)returningTile).repaint();}
  }else if(reveal==0)restoreTile();
  // Let the controls disappear before the dates underneath become legible.
  viewerBackdrop.setAlpha(Math.round(255*(1-reveal*reveal)));
  float alpha=chromeHidden?0:Math.max(0,1-reveal*3.5f);
  viewerTop.setAlpha(alpha);viewerBottom.setAlpha(alpha);
 }
 void restoreTile(){
  if(returningTile!=null){returningTile.setAlpha(1);if(returningTile instanceof MiniTile)((MiniTile)returningTile).repaint();returningTile=null;}
 }
 void chrome(boolean hide,boolean animate){
  chromeHidden=hide;
  for(View bar:new View[]{viewerTop,viewerBottom}){
   bar.animate().cancel();
   if(!hide)bar.setVisibility(View.VISIBLE);
   float alpha=hide?0:1;
   if(animate&&motionEnabled()){
    bar.animate().alpha(alpha).setDuration(170).withEndAction(()->{
     if(hide&&chromeHidden)bar.setVisibility(View.INVISIBLE);
    }).start();
   }else{bar.setAlpha(alpha);bar.setVisibility(hide?View.INVISIBLE:View.VISIBLE);}
  }
 }
 PhotoStage stage;
 Zoom photo;
 MediaPlayer player;
 Vault.Video video;
 SeekBar timeline;

 int at;
 volatile int epoch;
 ImageButton viewerPick;
 void syncViewerPick(){
  if(viewerPick==null||sequence==null||at<0||at>=sequence.size())return;
  boolean on=selection.has(sequence.get(at).tag);
  viewerPick.setSelected(on);
  viewerPick.setContentDescription(on?"取消选中这张":"选中这张");
  viewerPick.setImageDrawable(new Ui.Symbol(this,on?"photoMarked":"photoUnmarked",25,on?green:fg));
  details.setText("已选 "+selection.count()+" 项");
 }
 List<Vault.Item> sequence;
 void clearViewerViews(){
   if(status!=null){status.cancelTimeout();status=null;}
   ((FilmStrip)film).hideLens();film.removeAllViews();stage=null;viewerBody=null;viewerTop=viewerBottom=viewerTitle=viewerNav=film=null;
   enhanceButton=viewerMore=null;backButton=infoButton=filmButton=firstFrame=null;actionSymbol=null;totalTime=null;action=details=viewerDate=elapsed=null;pause=audio=null;viewerDock=null;timeline=null;
   viewerPick=null;heartButton=null;viewerBackdrop=null;
 }
 void buildViewer(){
  viewerBody=new FrameLayout(this){
   @Override protected void onMeasure(int w,int h){
    int width=MeasureSpec.getSize(w);
    if(this==viewerBody&&viewerDock!=null)fitViewer(width,MeasureSpec.getSize(h));
    super.onMeasure(w,h);
   }
  };viewerBody.setMotionEventSplittingEnabled(false);
  viewerBody.setBackground(viewerBackdrop=new ColorDrawable(bg));
  stage=new PhotoStage();viewerBody.addView(stage,new FrameLayout.LayoutParams(-1,-1));
  viewerTop=row(false);viewerTop.setPadding(dp(14),dp(10),dp(14),dp(26));
  add(viewerTop,backButton=icon(BACK,"返回相册",this::closePhoto),dp(48),dp(48),0,0);
  viewerTitle=row(true);viewerTitle.setGravity(Gravity.CENTER);pad(viewerTitle,selection.active?2:15,6);
  viewerDate=text("",15,fg,true);viewerDate.setSingleLine();viewerDate.setEllipsize(TextUtils.TruncateAt.END);
  details=text("",12,muted,false);details.setGravity(Gravity.CENTER);details.setMaxLines(1);
  viewerTitle.addView(viewerDate);viewerTitle.addView(details,new LinearLayout.LayoutParams(-1,-2));
  LinearLayout center=row(false);center.setGravity(Gravity.CENTER);center.addView(viewerTitle);
  add(viewerTop,center,0,-2,1,0);
  enhanceButton=headerIcon("wand","画质增强",()->{
   if(sequence!=null&&player==null&&stage.idle())new Enhancement(this,sequence.get(at)).show();
  });
  add(viewerTop,enhanceButton,dp(44),dp(48),0,0);
  add(viewerTop,infoButton=icon(INFO,"照片详情",this::showInfo),dp(44),dp(48),0,0);
  viewerTitle.setOnClickListener(v->showInfo());
  viewerMore=headerIcon("more","更多操作",()->movement.menu());
  add(viewerTop,viewerMore,dp(44),dp(48),0,0);
  if(selection.active&&guide==null){
   viewerPick=new ImageButton(this);
   viewerPick.setBackground(touchSurface(Color.TRANSPARENT,24));viewerPick.setScaleType(ImageView.ScaleType.CENTER);
   viewerPick.setOnClickListener(v->{
    if(sequence==null||!selection.active||!stage.idle()||at<0||at>=sequence.size())return;
    selection.toggle(sequence.get(at).tag);refreshSelection();syncViewerPick();
   });
   add(viewerTop,viewerPick,dp(42),dp(48),0,0);
  }
  viewerBody.addView(viewerTop,new FrameLayout.LayoutParams(-1,-2,Gravity.TOP));
  viewerBottom=row(true);viewerBottom.setGravity(Gravity.CENTER_HORIZONTAL);viewerBottom.setPadding(dp(14),dp(19),dp(14),dp(12));
  status=new ViewerHint();
  viewerBottom.addView(status);
  filmOpen=false;film=new FilmStrip();film.setVisibility(View.GONE);film.setGravity(Gravity.CENTER);viewerBottom.addView(film);
  // The two outer actions stay put as the center changes between photo and video.
  viewerDock=new LinearLayout(this){
   protected void onMeasure(int w,int h){
    super.onMeasure(MeasureSpec.makeMeasureSpec(Math.min(dp(inlineVideo?840:420),MeasureSpec.getSize(w)),MeasureSpec.EXACTLY),h);
   }
  };
  viewerDock.setOrientation(LinearLayout.VERTICAL);
  viewerDock.setClickable(true);
  viewerNav=row(false);pad(viewerNav,4,1);
  heartButton=icon(HEART,"加入个人收藏",this::toggleFavorite);
  filmButton=new ImageButton(this);filmButton.setPadding(0,0,0,0);
  filmButton.setScaleType(ImageView.ScaleType.CENTER);filmButton.setOnClickListener(v->toggleFilm());
  action=button("",false,this::openOriginal);
  action.setCompoundDrawablePadding(dp(6));action.setTextSize(TypedValue.COMPLEX_UNIT_SP,14);
  action.setOnLongClickListener(v->{
   if(sequence==null||player!=null||!v.isEnabled()||!stage.idle())return false;
   Vault.Item x=sequence.get(at);
   if(x.enhanced()){nextEnhanced=false;openOriginal();return true;}
   if(!x.phoneMovie()||vault.token().isEmpty())return false;
   compatible(x);return true;
  });action.setBackgroundColor(Color.TRANSPARENT);
  action.setMaxLines(1);action.setEllipsize(TextUtils.TruncateAt.END);pad(action,20,0);
  arrangeViewerActions();
  viewerDock.addView(viewerNav,-1,-2);
  LinearLayout.LayoutParams dock=new LinearLayout.LayoutParams(-1,-2);dock.topMargin=dp(9);
  viewerBottom.addView(viewerDock,dock);
  viewerGeometry=-1;
  viewerBody.addView(viewerBottom,new FrameLayout.LayoutParams(-1,-2,Gravity.BOTTOM));
 }
 boolean inlineVideo;
 int viewerGeometry=-1;
 // Size from the dialog's actual content bounds, including split screen and rotation.
 // Keep the live TextureView, playback progress, zoom and film selection attached.
 void fitViewer(int width,int height){
  boolean wide=compactWindow(width,height);
  boolean playing=controls!=null;
  boolean inline=wide&&playing&&width>=dp(580);
  int mode=(wide?1:0)|(playing?2:0)|(inline?4:0);
  if(viewerGeometry==mode)return;
  viewerGeometry=mode;inlineVideo=inline;
  viewerTop.setPadding(dp(14),dp(wide?3:10),dp(14),dp(wide?12:26));
  viewerTitle.setOrientation(wide?LinearLayout.HORIZONTAL:LinearLayout.VERTICAL);
  viewerTitle.setMinimumHeight(wide?dp(48):0);
  pad(viewerTitle,selection.active?2:15,wide?0:6);
  details.setLayoutParams(new LinearLayout.LayoutParams(wide?-2:-1,-2));
  details.setPadding(wide?dp(12):0,0,0,0);
  centerViewerTitle(wide,width);
  viewerBottom.setPadding(dp(14),dp(wide?10:19),dp(14),dp(wide?5:12));
  status.setPadding(0,dp(wide?14:50),0,dp(wide?4:9));
  ((LinearLayout.LayoutParams)viewerDock.getLayoutParams()).topMargin=dp(wide?3:9);
  viewerDock.setGravity(Gravity.CENTER_VERTICAL);
  viewerDock.setOrientation(inline?LinearLayout.HORIZONTAL:LinearLayout.VERTICAL);
  viewerNav.setLayoutParams(new LinearLayout.LayoutParams(inline?dp(288):-1,-2));
  if(playing){
   controls.setLayoutParams(new LinearLayout.LayoutParams(inline?0:-1,dp(48),inline?1:0));
   // Overlay controls in landscape. Hiding chrome must reveal the entire fitted video.
   stage.setPadding(0,wide?0:dp(68),0,wide?0:dp(126));
  }
 }
 void centerViewerTitle(boolean wide,int width){
  // Balance the actual visible tools opposite the single back arrow.
  int delta=(infoButton.getLayoutParams().width+viewerMore.getLayoutParams().width
   +(enhanceButton.getVisibility()==View.VISIBLE?enhanceButton.getLayoutParams().width:0)
   +(viewerPick==null?0:viewerPick.getLayoutParams().width))-backButton.getLayoutParams().width;
  View center=(View)viewerTitle.getParent();
  center.setPadding(wide?Math.max(0,Math.min(delta,width-dp(365))):0,0,0,0);
 }
 // Shared side actions stay in place whether viewing a still or a playing video.
 void arrangeViewerActions(){
  viewerNav.removeAllViews();
  boolean playing=controls!=null;
  View[] buttons=playing?new View[]{heartButton,audio,pause,firstFrame,filmButton}
                        :new View[]{heartButton,action,filmButton};
  for(int i=0;i<buttons.length;i++){
   View b=buttons[i];
   if(i>0)add(viewerNav,new android.widget.Space(this),0,1,1,0);
   if(b==action){
    int width=Math.min(dp(448),getResources().getDisplayMetrics().widthPixels);
    action.setMaxWidth(Math.max(dp(96),width-dp(140)));
    add(viewerNav,action,ViewGroup.LayoutParams.WRAP_CONTENT,dp(48),0,0);
   }else add(viewerNav,b,dp(48),dp(48),0,0);
  }
 }
 void show(int i){
  if(viewer!=null||i<0||i>=shown.size())return;
  final int openedTab=tab;
  sequence=shown;chromeHidden=false;reveal=0;
  viewer=new Dialog(this,albumTheme());
  Window window=viewer.getWindow();
  if(window!=null){
   window.setBackgroundDrawable(new ColorDrawable(Color.TRANSPARENT));
   window.clearFlags(WindowManager.LayoutParams.FLAG_DIM_BEHIND);
   window.setWindowAnimations(0);
  }
  buildViewer();
  viewer.setContentView(viewerBody);
  viewer.setOnKeyListener((d,key,event)->{
   if(key!=KeyEvent.KEYCODE_BACK)return false;
   if(event.getAction()==KeyEvent.ACTION_UP&&!event.isCanceled()){if(movement.menu!=null)movement.dismiss(null);else if(infoShade!=null)hideInfo();else closePhoto();}
   return true;
  });
  viewer.setOnDismissListener(d->{
   movement.menu=null;endInfo();heartButton=null;
   Vault.Item last=sequence!=null&&at>=0&&at<sequence.size()?sequence.get(at):null;
   if(favoritesChanged&&tab==FAVORITES&&!isDestroyed()){
    int row=grid.getFirstVisiblePosition();filter();grid.setSelection(Math.min(row,Math.max(0,adapter.getCount()-1)));
   }
   favoritesChanged=false;
   if(last!=null&&openedTab==tab&&!isDestroyed()&&!isFinishing()){
    int target=photoIndex(last,at);
    if(target>=0){
     revealPhoto(target);
     ((PinchGrid)grid).hint(target);
    }
   }
   restoreTile();filmGeneration++;epoch++;release();stage.clearPages();sequence=null;viewer=null;
   clearViewerViews();
   if(!isDestroyed()&&night!=galleryNight)handler.post(checkAppearance);
  });
  styleViewer();viewer.show();if(window!=null)window.setLayout(-1,-1);
  display(i);
  Zoom first=photo;
  first.addOnLayoutChangeListener(new View.OnLayoutChangeListener(){
   public void onLayoutChange(View v,int l,int t,int r,int b,int ol,int ot,int or,int ob){
    v.removeOnLayoutChangeListener(this);
    if(v.isAttachedToWindow()&&first==photo)first.openFromGrid();
   }
  });
 }
 int finding=-1;
 void findSimilar(Vault.Item item){
  if(viewer==null||sequence.get(at)!=item||photo==null||photo.closing||finding==epoch)return;
  final int serial=finding=epoch;
  loadingMessage("正在查找相似照片…");
  jobs.execute(()->{
   try{
    List<String> ids=vault.similar(item);String title=ids.remove(0);
    ui(()->{
     if(epoch!=serial||viewer==null||photo==null||photo.closing)return;
     finding=-1;
     if(!stage.idle()){message("");return;}
     if(ids.isEmpty()){message("没有可用的相似照片，请同步后再试");return;}
     viewer.dismiss();setResults(4,title,ids);
    });
   }catch(Exception e){ui(()->{
    if(epoch==serial&&viewer!=null){finding=-1;message(reason(e));}
   });}
  });
 }
 void closePhoto(){
  if(feedback!=null)feedback.clear();
  if(photo==null){viewer.dismiss();return;}
  if(photo.closing)return;
  stage.stopAnimation();stage.recycleTracker();stage.motion.reset();stage.position();
  photo.returnToGrid();
 }
 void display(int i){
  if(sequence==null||i<0||i>=sequence.size())return;
  int dir=i-at;
  if(photo!=null&&stage.idle()&&Math.abs(dir)==1&&(dir<0?stage.before:stage.after)!=null){
   // A scrub across adjacent thumbnails can adopt the already loaded neighbour.
   stage.commit(dir);
   return;
  }
  ++epoch;release();stage.clearPages();at=i;
  stage.setPadding(0,0,0,0);
  photo=preview(i);stage.before=preview(i-1);stage.after=preview(i+1);
  stage.position();caption();
 }
 void updateViewerDate(){
  String day=sequence.get(at).date.substring(0,10),date=dayLabel(day);
  int available=getResources().getDisplayMetrics().widthPixels-dp(viewerPick==null?162:254);
  viewerDate.setText(viewerDate.getPaint().measureText(date)>available?day:date);
 }
 void caption(){
  Vault.Item x=sequence.get(at);
  markHeart(heartButton,favorite(x));
  updateViewerDate();
  details.setText((at+1)+" / "+sequence.size());syncViewerPick();
  retryClip=null;
  enhanceButton.setVisibility(x.video||x.enhanced()?View.GONE:View.VISIBLE);
  if(viewerGeometry>=0)centerViewerTitle((viewerGeometry&1)!=0,viewerBody.getWidth());
  nextEnhanced=x.enhanced();
  action.setEnabled(true);viewerAction(x.video?"播放视频":nextEnhanced?"查看增强版":"查看原图",x.video?"filmPlay":nextEnhanced?"wand":"original");
  action.setTooltipText(x.phoneMovie()?"长按兼容播放":x.enhanced()?"长按查看原图":null);
  String hint=x.phoneMovie()?"长按播放视频可兼容播放":x.enhanced()?"长按查看原图":"";
  status.show(hint,"hintInfo",true);
  backdrop(0);refreshFilm();
  if(guide==null&&!((FilmStrip)film).tracking)followPhoto();
 }
 // The viewer owns one hint. Only tips expire; waiting and errors last until replaced.
 final class ViewerHint extends LinearLayout {
  final TextView label;
  final ImageView icon;
  final Runnable expire=this::fade;
  String glyph;
  ViewerHint(){
   super(Main.this);
   setGravity(Gravity.CENTER);setVisibility(GONE);
   // Extend the shared bottom wash behind the text without moving the dock.
   setPadding(0,dp(50),0,dp(9));
   icon=new ImageView(Main.this);addView(icon,dp(18),dp(18));
   label=text("",14,fg,false);label.setGravity(Gravity.CENTER);
   label.setMaxLines(3);label.setEllipsize(TextUtils.TruncateAt.END);
   label.setAccessibilityLiveRegion(ACCESSIBILITY_LIVE_REGION_POLITE);
   LayoutParams lp=new LayoutParams(-2,-2);lp.setMarginStart(dp(7));addView(label,lp);
  }
  CharSequence getText(){return label.getText();}
  void style(){
   label.setTextColor(fg);
   if(glyph!=null)icon.setImageDrawable(new Ui.Symbol(Main.this,glyph,18,green));
  }
  void cancelTimeout(){
   icon.clearAnimation();
   handler.removeCallbacks(expire);
   animate().cancel();
  }
  void show(String value,String symbol,boolean temporary){
   cancelTimeout();
   setAlpha(1f);setTranslationY(0);
   viewerBottom.invalidate();
   label.setText(value);
   glyph=symbol;
   boolean visible=!value.isEmpty();
   setVisibility(visible?VISIBLE:GONE);
   if(!visible)return;
   style();
   if("hintBusy".equals(symbol)&&motionEnabled()){
    int pivot=android.view.animation.Animation.RELATIVE_TO_SELF;
    android.view.animation.RotateAnimation spin=new android.view.animation.RotateAnimation(0,360,pivot,.5f,pivot,.5f);
    spin.setDuration(1300);spin.setRepeatCount(android.view.animation.Animation.INFINITE);
    spin.setInterpolator(new android.view.animation.LinearInterpolator());icon.startAnimation(spin);
   }
   if(temporary)handler.postDelayed(expire,2600);
  }
  void fade(){
   if(!motionEnabled()){hideTip();return;}
   animate().alpha(0).translationY(dp(3)).setDuration(170)
     .setUpdateListener(frame->{if(viewerBottom!=null)viewerBottom.invalidate();})
     .withEndAction(this::hideTip).start();
  }
  void hideTip(){setVisibility(GONE);label.setText("");}
 }
 void loadingMessage(String s){status.show(s,"hintBusy",false);}
 void previewHint(boolean enhanced){status.show((enhanced?"增强版":"原图")+"预览，双指或双击缩放","hintZoom",true);}
 void message(String s){status.show(s,"hintAlert",false);}
 // While scrubbing, keep the tile positions fixed. The strip recenters once on release.
 class FilmStrip extends LinearLayout{
  int start;
  boolean tracking;
  ImageView loupe;
  int lensIndex=-1;
  void hideLens(){
   if(loupe!=null){
    if(loupe.getParent() instanceof ViewGroup)((ViewGroup)loupe.getParent()).removeView(loupe);
    guard(loupe,null);loupe.setImageDrawable(null);loupe=null;
   }
   lensIndex=-1;
  }
  void magnify(int target,float atX){
   if(viewerBody==null||target<0||target>=sequence.size())return;
   int size=dp(104);
   if(loupe==null){
    loupe=new Thumbnail(Main.this);
    loupe.setScaleType(ImageView.ScaleType.CENTER_CROP);
    loupe.setBackground(fill(placeholder,15));loupe.setClipToOutline(true);
    loupe.setElevation(dp(8));viewerBody.addView(loupe,new FrameLayout.LayoutParams(size,size));
    // Magnify owns translation. An entrance animation resetting translationY
    // would move the lens over the viewer header after the pointer stopped.
    if(Motion.enabled()){
     loupe.setAlpha(.5f);loupe.animate().alpha(1).setDuration(140).start();
    }
   }
   if(lensIndex!=target){
    lensIndex=target;Vault.Item item=sequence.get(target);guard(loupe,item);
    loupe.setImageBitmap(fallback(item.key()));
    ImageView targetView=loupe;
    if(!shielded(item))requestPreview(item,false,()->target==lensIndex&&loupe==targetView&&film==this,targetView::setImageBitmap);
   }
   float center=viewerBottom.getX()+getX()+atX;
   loupe.setX(Math.max(dp(6),Math.min(viewerBody.getWidth()-size-dp(6),center-size*.5f)));
   loupe.setY(Math.max(0,viewerBottom.getY()+getY()-size-dp(10)));
   focus(target);details.setText((target+1)+" / "+sequence.size());
  }
  FilmStrip(){super(Main.this);setOrientation(HORIZONTAL);}
  @Override public boolean onInterceptTouchEvent(MotionEvent e){
   if(e.getActionMasked()==MotionEvent.ACTION_DOWN)
    return stage!=null&&stage.idle()&&getChildCount()>0;
   return tracking;
  }
  @Override public boolean onTouchEvent(MotionEvent e){
   int action=e.getActionMasked();
   if(action==MotionEvent.ACTION_DOWN)tracking=true;
   if(!tracking||stage==null||photo==null||film!=this)return false;
   if(e.getPointerCount()>1||action==MotionEvent.ACTION_CANCEL){
    tracking=false;hideLens();details.setText((at+1)+" / "+sequence.size());syncViewerPick();refreshFilm();followPhoto();return true;
   }
   if(action==MotionEvent.ACTION_MOVE||action==MotionEvent.ACTION_UP){
    for(int j=0;j<getChildCount();j++){
     View tile=getChildAt(j);
     if(e.getX()<tile.getLeft()||e.getX()>=tile.getRight())continue;
     int target=start+j;
     if(action==MotionEvent.ACTION_MOVE)magnify(target,e.getX());
     else if(target!=at&&target<sequence.size()&&stage.idle())display(target);
     break;
    }
   }
   if(action==MotionEvent.ACTION_UP){tracking=false;hideLens();details.setText((at+1)+" / "+sequence.size());syncViewerPick();refreshFilm();followPhoto();}
   return true;
  }
  void highlight(){
   for(int j=0;j<getChildCount();j++){
    FrameLayout tile=(FrameLayout)getChildAt(j);
    boolean active=start+j==at;
    if(active!=tile.isSelected()||active){
     tile.setSelected(active);
     InsetDrawable outline=(InsetDrawable)tile.getForeground();
     ((GradientDrawable)outline.getDrawable()).setStroke(active?dp(2):0,active?green:Color.TRANSPARENT);
    }
   }
   focus(at);
  }
  // Visual emphasis follows the finger; the hit areas never move or need measuring.
  void focus(float index){
   for(int j=0;j<getChildCount();j++){
    float amount=Math.max(0f,1f-Math.abs(start+j-index));
    float scale=.81f+.19f*amount;
    View v=((FrameLayout)getChildAt(j)).getChildAt(0);
    if(v.getScaleX()!=scale){v.setScaleX(scale);v.setScaleY(scale);}
   }
  }
  FrameLayout newSlot(){
   FrameLayout tile=new FrameLayout(Main.this);
   ImageView iv=new Thumbnail(Main.this);iv.setScaleType(ImageView.ScaleType.CENTER_CROP);
   GradientDrawable border=fill(Color.TRANSPARENT,9);
   iv.setBackground(fill(placeholder,9));tile.setForeground(new InsetDrawable(border,dp(1)));iv.setClipToOutline(true);
   tile.addView(iv,new FrameLayout.LayoutParams(dp(46),dp(46),Gravity.CENTER));
   tile.setOnClickListener(v->{
    int slot=indexOfChild(v);
    if(slot>=0&&film==this&&stage.idle()&&start+slot!=at)display(start+slot);
   });
   return tile;
  }
  void bind(int first,int count){
   int delta=first-start;
   if(getChildCount()==count&&Math.abs(delta)==1){
    // The six overlapping thumbnails keep their bitmap and any in-flight request.
    View edge=getChildAt(delta>0?0:count-1);
    removeView(edge);addView(edge,delta>0?count-1:0);
   }
   start=first;setTranslationX(0);
   if(getChildCount()>count)removeViews(count,getChildCount()-count);
   while(getChildCount()<count)addView(newSlot(),new LinearLayout.LayoutParams(dp(48),dp(48)));
   final int generation=filmGeneration;
   for(int j=0;j<count;j++){
    int index=first+j;
    Vault.Item item=sequence.get(index);
    FrameLayout tile=(FrameLayout)getChildAt(j);
    if(tile.getTag()==item)continue;
    tile.setTag(item);tile.setContentDescription("第 "+(index+1)+" 项，"+item.name);
    ImageView iv=(ImageView)tile.getChildAt(0);
    guard(iv,item);iv.setImageBitmap(fallback(item.key()));
    requestPreview(item,false,()->generation==filmGeneration&&film==this&&tile.getParent()==this&&tile.getTag()==item,iv::setImageBitmap);
   }
   highlight();
  }
 }
 void refreshFilm(){
  FilmStrip strip=(FilmStrip)film;
  if(strip.tracking){strip.highlight();return;}
  int width=getResources().getConfiguration().screenWidthDp;
  int count=Math.min(sequence.size(),width>=380?7:width>=270?5:3);
  boolean many=count>1;
  filmButton.setVisibility(many?View.VISIBLE:View.INVISIBLE);
  if(!filmOpen||!many){
   if(film.getVisibility()!=View.GONE){
    film.animate().cancel();film.setAlpha(1);film.setTranslationY(0);strip.hideLens();
    filmGeneration++;film.removeAllViews();film.setVisibility(View.GONE);
   }
   if(filmButton.isSelected())filmStyle();
   return;
  }
  film.setVisibility(View.VISIBLE);if(!filmButton.isSelected())filmStyle();
  strip.bind(Math.max(0,Math.min(at-count/2,sequence.size()-count)),count);
 }
 View gridCell(){
  if(sequence==null)return null;
  String key=sequence.get(at).key();
  for(int i=0;i<grid.getChildCount();i++){
   View line=grid.getChildAt(i);
   if(!(line instanceof LinearLayout))continue;
   LinearLayout row=(LinearLayout)line;
   for(int j=0;j<row.getChildCount();j++){
    View cell=row.getChildAt(j);
    if(cell.getTag() instanceof Vault.Item&&key.equals(((Vault.Item)cell.getTag()).key()))return cell;
   }
  }
  return null;
 }
 int photoIndex(Vault.Item item,int guess){
  if(guess>=0&&guess<shown.size()&&item.id.equals(shown.get(guess).id))return guess;
  for(int i=0;i<shown.size();i++)if(item.id.equals(shown.get(i).id))return i;
  return -1;
 }
 void followPhoto(){
  if(sequence!=null&&at>=0&&at<sequence.size())revealPhoto(photoIndex(sequence.get(at),at));
 }
 void revealPhoto(int index){
  if(index<0||index>=shown.size()||grid.getHeight()==0)return;
  int row=adapter.photoRow(index);
  if(row>=adapter.rows.size())return;
  View line=grid.getChildAt(row-grid.getFirstVisiblePosition());
  int header=pinned.getVisibility()==View.VISIBLE?pinned.getHeight():0;
  int lo=grid.getPaddingTop()+header,hi=grid.getHeight()-grid.getPaddingBottom();
  if(line instanceof ViewGroup&&!grid.isLayoutRequested()){
   View tile=((ViewGroup)line).getChildAt(index-adapter.rows.get(row).start);
   if(tile!=null&&line.getTop()+tile.getTop()>=lo&&line.getTop()+tile.getBottom()<=hi)return;
  }
  positionTile(index,(lo+hi)/2);
 }
 Zoom preview(int i){
  if(i<0||i>=sequence.size())return null;
  Vault.Item item=sequence.get(i);
  Zoom page=new Zoom();
  stage.addView(page,new FrameLayout.LayoutParams(-1,-1));
  requestPreview(item,true,()->!page.detached&&stage!=null&&page.getParent()==stage,page::putPreview);
  return page;
 }
 class PhotoStage extends FrameLayout {
  final int gap=dp(12),slop=ViewConfiguration.get(Main.this).getScaledTouchSlop();
  final PageMotion motion=new PageMotion();
  Zoom before,after;
  VelocityTracker tracker;
  android.animation.ValueAnimator animator;
  PhotoStage(){super(Main.this);setClipChildren(true);}
  int span(){return getWidth()+gap;}
  void position(){
   if(photo==null)return;
   float x=motion.offset;
   if(before!=null)before.setTranslationX(x-span());
   photo.setTranslationX(x);
   if(after!=null)after.setTranslationX(x+span());
   if(film instanceof FilmStrip&&film.getVisibility()==VISIBLE){
    FilmStrip strip=(FilmStrip)film;
    float delta=-x/Math.max(1,span());
    strip.focus(at+delta);
    // Slide the existing strip only when committing the page would recenter it.
    int count=strip.getChildCount(),next=at+(delta<0?-1:1);
    int first=Math.max(0,Math.min(next-count/2,sequence.size()-count));
    strip.setTranslationX(strip.tracking||first==strip.start?0:-delta*dp(48));
   }
  }
  void recycleTracker(){if(tracker!=null){tracker.recycle();tracker=null;}}
  void stopAnimation(){
   if(animator!=null){animator.removeAllListeners();animator.cancel();animator=null;}
  }
  void clearPages(){
   stopAnimation();recycleTracker();motion.reset();
   if(photo!=null)photo.stopTween();
   before=after=photo=null;removeAllViews();
  }
  protected void onSizeChanged(int w,int h,int oldW,int oldH){
   super.onSizeChanged(w,h,oldW,oldH);
   if(photo!=null){stopAnimation();recycleTracker();motion.reset();position();}
  }
  void commit(int dir){
   if(dir!=0){
    ++epoch;at+=dir;
    Zoom old=photo;
    if(dir>0){
     if(before!=null)removeView(before);
     before=old;photo=after;after=preview(at+1);
    }else{
     if(after!=null)removeView(after);
     after=old;photo=before;before=preview(at-1);
    }
    // Keep the incoming view attached, even when its preview was loaded asynchronously.
    old.stopTween();old.pose.reset();old.turns=0;old.mirrored=false;old.dragging=false;
    if(old.previewBitmap!=null)old.put(old.previewBitmap);
    else{old.setImageDrawable(null);old.adjust();}
    caption();
   }
   motion.reset();position();
  }
  void settle(final int dir,float speed){
   stopAnimation();
   float end=-dir*span();
   if(!motionEnabled()||Math.abs(end-motion.offset)<.5f){commit(dir);return;}
   animator=android.animation.ValueAnimator.ofFloat(motion.offset,end);
   animator.setDuration(motion.duration(end,speed,span()));
   animator.setInterpolator(new android.view.animation.DecelerateInterpolator(1.5f));
   animator.addUpdateListener(a->{motion.offset=(Float)a.getAnimatedValue();position();});
   animator.addListener(new android.animation.AnimatorListenerAdapter(){
    public void onAnimationEnd(android.animation.Animator a){
     if(a!=animator)return;
     animator=null;commit(dir);
    }
   });
   animator.start();
  }
  boolean idle(){return tracker==null&&animator==null&&(photo==null||photo.tween==null&&!photo.closing);}
  void step(int dir){
   if(!idle())return;
   if(photo==null){display(at+dir);return;}
   if(tracker!=null||animator!=null||(dir<0?before:after)==null)return;
   settle(dir,0);
  }
  public boolean onInterceptTouchEvent(MotionEvent e){return photo!=null||super.onInterceptTouchEvent(e);}
  public boolean onTouchEvent(MotionEvent e){
   if(photo==null)return super.onTouchEvent(e);
   if(photo.closing)return true;
   int code=e.getActionMasked();
   if(code==MotionEvent.ACTION_DOWN){
    stopAnimation();recycleTracker();tracker=VelocityTracker.obtain();
    // Rebase on the nearer image when grabbing a moving page.
    if(Math.abs(motion.offset)>span()*.5f){
     int dir=motion.offset<0?1:-1;
     float remaining=motion.offset+dir*span();
     commit(dir);motion.offset=remaining;position();
    }
    motion.begin(e.getX(),e.getY(),photo.pose.scale<=1);
   }
   if(tracker==null)return true;
   tracker.addMovement(e);
   if(e.getPointerCount()>1||code==MotionEvent.ACTION_POINTER_DOWN){
    motion.mode=PageMotion.BLOCKED;
    if(motion.offset!=0){motion.offset=0;position();}
   }
   photo.onTouchEvent(e);
   if(tracker==null||photo==null)return true;
   if(photo.pose.scale>1||photo.multi||photo.dragging)motion.mode=PageMotion.BLOCKED;
   if(code==MotionEvent.ACTION_MOVE&&motion.drag(e.getX(),e.getY(),slop,span(),before!=null,after!=null))position();
   if(code==MotionEvent.ACTION_UP||code==MotionEvent.ACTION_CANCEL){
    tracker.computeCurrentVelocity(1000);
    float vx=tracker.getXVelocity();
    int dir=code==MotionEvent.ACTION_CANCEL?0:motion.destination(vx,span(),getResources().getDisplayMetrics().density,before!=null,after!=null);
    recycleTracker();
    if(motion.offset!=0)settle(dir,vx);else motion.reset();
   }
   return true;
  }
 }
 boolean nextEnhanced;
 void openOriginal(){
  if(!stage.idle())return;
  if(vault.token().isEmpty()){viewer.dismiss();connectDialog();return;}
  Vault.Item x=sequence.get(at);
  if(x.video){if(retryClip==x)compatible(x);else play(x);return;}
  boolean enhanced=nextEnhanced&&x.enhanced();
  int serial=epoch;action.setEnabled(false);loadingMessage(enhanced?"正在从电脑读取增强版…":"正在连接电脑并读取原图…");
  media.execute(()->{
   try{
    Bitmap b=vault.picture(x,enhanced,()->epoch==serial);
    ui(()->{if(epoch==serial&&photo!=null&&!photo.closing){
     online=true;deck.invalidatePage(4);photo.put(b);
     previewHint(enhanced);
     nextEnhanced=x.enhanced()&&!enhanced;
     viewerAction(nextEnhanced?"查看增强版":enhanced?"查看原图":"已打开原图",nextEnhanced?"wand":"original");
     action.setEnabled(x.enhanced());
    }});
   }catch(Throwable e){ui(()->{if(epoch==serial){
    if(enhanced){nextEnhanced=false;viewerAction("查看原图","original");message("增强版暂不可用，请更新预览或查看原图");}
    else message(reason(e));
    action.setEnabled(true);
   }});}
  });
 }
 class Zoom extends ImageView {
  volatile boolean detached;
  final PhotoMotion pose=new PhotoMotion();
  float twistScale,twistX,twistY;
  int turns;
  boolean mirrored;
  // A view-only transform. Original, preview and share bytes remain untouched.
  void orient(int step,boolean mirror){
   stopTween();pose.reset();dragging=pinching=false;
   if(mirror)mirrored=!mirrored;
   else if(step==0){turns=0;mirrored=false;}
   else turns=(turns+(mirrored?-step:step)+4)%4;
   adjust();backdrop(0);
  }
  float orientedWidth(){return turns%2==0?getDrawable().getIntrinsicWidth():getDrawable().getIntrinsicHeight();}
  float orientedHeight(){return turns%2==0?getDrawable().getIntrinsicHeight():getDrawable().getIntrinsicWidth();}
  final Matrix matrix=new Matrix();
  final Path mask=new Path();
  final RectF crop=new RectF();
  final GestureDetector gesture;
  android.animation.ValueAnimator tween;
  boolean pinching,multi,closing,entering,dragging,lifting;
  float fitWidth,fitHeight,downX,downY,round;
  float grabX,grabY,grabScale,grabReveal;
  boolean resumedDrag;
  Bitmap previewBitmap;
  Zoom(){
   super(Main.this);setScaleType(ScaleType.MATRIX);
   gesture=new GestureDetector(Main.this,new GestureDetector.SimpleOnGestureListener(){
    public boolean onDown(MotionEvent e){return true;}
    public boolean onSingleTapConfirmed(MotionEvent e){
     if(photo==Zoom.this&&!multi&&stage.idle())chrome(!chromeHidden,true);
     return true;
    }
    public boolean onDoubleTap(MotionEvent e){
     if(photo!=Zoom.this||closing)return true;
     stage.motion.mode=PageMotion.BLOCKED;
     boolean enlarge=pose.scale<=1.01f;
     float target=enlarge?3:1;
     // Pan towards the tapped feature, even for a portrait in a wide viewport.
     zoomTo(target,(getWidth()/2f-e.getX())*(target-1),(getHeight()/2f-e.getY())*(target-1));
     return true;
    }
    public boolean onScroll(MotionEvent a,MotionEvent b,float dx,float dy){
     if(!multi&&pose.scale>1&&tween==null){pose.x-=dx;pose.y-=dy;adjust();}
     return true;
    }
   });
   gesture.setIsLongpressEnabled(false);
  }
  void putPreview(Bitmap b){previewBitmap=b;if(getDrawable()==null)put(b);}
  void put(Bitmap b){setImageBitmap(b);adjust();}
  public void onSizeChanged(int w,int h,int ow,int oh){
   super.onSizeChanged(w,h,ow,oh);
   if(ow>0&&oh>0){
    boolean exit=closing;
    stopTween();setRotation(0);pinching=dragging=false;
    if(pose.scale<1||exit)pose.reset();
    if(this==photo)backdrop(0);
   }
   adjust();
  }
  void adjust(){
   if(getDrawable()==null||getWidth()==0||getHeight()==0)return;
   float w=orientedWidth(),h=orientedHeight();
   float f=Math.min(getWidth()/w,getHeight()/h);
   fitWidth=w*f;fitHeight=h*f;
   if(!dragging)pose.constrain(getWidth(),getHeight(),fitWidth,fitHeight);
   float dw=fitWidth*pose.scale,dh=fitHeight*pose.scale;
   float x=(getWidth()-dw)/2+pose.x,y=(getHeight()-dh)/2+pose.y;
   crop.set(x,y,x+dw,y+dh);round=dp(20)*pose.reveal();
   place(f*pose.scale,x,y);
   if(photo==this&&pinching&&!closing&&pose.scale>=1)Feedback.scale(Main.this,pose.scale);
  }
  void place(float scale,float left,float top){
   if(turns==0&&!mirrored){matrix.setScale(scale,scale);matrix.postTranslate(left,top);}
   else{
    matrix.setTranslate(-getDrawable().getIntrinsicWidth()*.5f,-getDrawable().getIntrinsicHeight()*.5f);
    matrix.postRotate(turns*90);
    matrix.postScale(mirrored?-scale:scale,scale);
    matrix.postTranslate(left+orientedWidth()*scale*.5f,top+orientedHeight()*scale*.5f);
   }
   setImageMatrix(matrix);invalidate();
  }
  protected void onDraw(Canvas c){
   if(round==0&&!entering&&!closing){super.onDraw(c);return;}
   int save=c.save();mask.rewind();mask.addRoundRect(crop,round,round,Path.Direction.CW);
   c.clipPath(mask);super.onDraw(c);c.restoreToCount(save);
  }
  void stopTween(){
   if(tween!=null){tween.removeAllListeners();tween.cancel();tween=null;}
   entering=closing=false;
  }
  protected void onDetachedFromWindow(){detached=true;stopTween();super.onDetachedFromWindow();}
  void animateTo(int ms,android.animation.ValueAnimator.AnimatorUpdateListener update,Runnable done){
   tween=android.animation.ValueAnimator.ofFloat(0,1);
   tween.setDuration(ms);tween.setInterpolator(EASE);
   tween.addUpdateListener(update);
   tween.addListener(new android.animation.AnimatorListenerAdapter(){
    public void onAnimationEnd(android.animation.Animator a){
     if(a!=tween)return;
     tween=null;if(Zoom.this==photo)done.run();
    }
   });
   tween.start();
  }
  void zoomTo(float end,float x,float y){
   stopTween();
   if(!motionEnabled()){
    dragging=false;pose.scale=end;pose.x=x;pose.y=y;adjust();backdrop(0);return;
   }
   float scale=pose.scale,sx=pose.x,sy=pose.y,start=reveal;
   animateTo(170,a->{
    float t=a.getAnimatedFraction();
    pose.scale=scale+(end-scale)*t;pose.x=sx+(x-sx)*t;pose.y=sy+(y-sy)*t;
    if(details!=null&&this==photo)details.setText(Math.round(pose.scale*100)+"%");
    adjust();backdrop(start*(1-t));
   },()->{
    dragging=false;pose.scale=end;pose.x=x;pose.y=y;adjust();backdrop(0);
    if(details!=null&&sequence!=null)details.setText((at+1)+" / "+sequence.size());
   });
  }
  RectF tileRect(){
   View cell=gridCell();
   if(cell==null||cell.getWidth()==0||getWidth()==0)return null;
   int[] a=new int[2],b=new int[2];cell.getLocationOnScreen(a);getLocationOnScreen(b);
   return new RectF(a[0]-b[0],a[1]-b[1],a[0]-b[0]+cell.getWidth(),a[1]-b[1]+cell.getHeight());
  }
  void openFromGrid(){
   if(getDrawable()==null||stage.tracker!=null)return;
   RectF tile=tileRect();if(tile!=null)transition(tile,true);
  }
  void returnToGrid(){
   if(closing)return;
   followPhoto();
   if(getDrawable()==null||fitWidth<=0||!isAttachedToWindow()){viewer.dismiss();return;}
   RectF tile=tileRect();
   if(tile==null){
    float x=getWidth()/2f,y=getHeight()/2f;
    tile=new RectF(x-dp(20),y-dp(20),x+dp(20),y+dp(20));
   }
   transition(tile,false);
  }
  // Interpolate the visible crop, using centre-crop at the tile and fit at the viewer.
  void transition(RectF tile,boolean open){
   stopTween();
   if(!motionEnabled()){
    if(open){adjust();backdrop(0);}else viewer.dismiss();
    return;
   }
   entering=open;closing=!open;
   float w=orientedWidth(),h=orientedHeight();
   float start=reveal,radius=round;
   RectF full=new RectF(crop);
   // Match the actual cell's image area when the grid is in original-ratio mode.
   if(fitTiles){
    float fit=Math.min(tile.width()/w,tile.height()/h);
    tile.inset((tile.width()-w*fit)/2f,(tile.height()-h*fit)/2f);
   }
   android.animation.ValueAnimator.AnimatorUpdateListener frame=a->{
    float t=a.getAnimatedFraction(),k=open?1-t:t;
    crop.set(full.left+(tile.left-full.left)*k,full.top+(tile.top-full.top)*k,
             full.right+(tile.right-full.right)*k,full.bottom+(tile.bottom-full.bottom)*k);
    round=radius+(dp(6)-radius)*k;
    float f=Math.max(crop.width()/w,crop.height()/h);
    place(f,crop.centerX()-w*f/2,crop.centerY()-h*f/2);
    backdrop(start+(1-start)*k);
   };
   animateTo(420,frame,()->{
    if(open){entering=false;adjust();backdrop(0);}
    else viewer.dismiss();
   });
  }
  public boolean onTouchEvent(MotionEvent e){
   if(closing)return true;
   int code=e.getActionMasked(),count=e.getPointerCount();
   if(code==MotionEvent.ACTION_DOWN){
    lifting=false;animate().cancel();setTranslationY(0);setRotation(0);
    boolean opening=entering;
    resumedDrag=!opening&&tween!=null&&(pose.scale<1||dragging);
    stopTween();pinching=multi=dragging=false;
    downX=e.getX();downY=e.getY();
    if(resumedDrag){
     // Resume exactly at the visible frame even when the spring is still returning.
     dragging=true;stage.motion.mode=PageMotion.BLOCKED;
     grabX=pose.x;grabY=pose.y;grabScale=pose.scale;grabReveal=reveal;return true;
    }
    if(opening||pose.scale<1){pose.reset();backdrop(0);adjust();}
   }
   if(code==MotionEvent.ACTION_CANCEL){
    if(lifting){lifting=false;setTranslationY(0);}
    setRotation(0);
    if(!multi)gesture.onTouchEvent(e);
    if(pinching||dragging||pose.scale<1)zoomTo(1,0,0);
    multi=pinching=false;return true;
   }
   if(count>1){
    if(lifting){lifting=false;setTranslationY(0);}
    if(!multi){
     MotionEvent cancel=MotionEvent.obtain(e);cancel.setAction(MotionEvent.ACTION_CANCEL);
     gesture.onTouchEvent(cancel);cancel.recycle();multi=true;
    }
    if(count>2){pinching=false;setRotation(0);return true;}
    float x=(e.getX(0)+e.getX(1)-getWidth())*.5f;
    float y=(e.getY(0)+e.getY(1)-getHeight())*.5f;
    float span=(float)Math.hypot(e.getX(0)-e.getX(1),e.getY(0)-e.getY(1));
    float angle=(float)Math.toDegrees(Math.atan2(e.getY(1)-e.getY(0),e.getX(1)-e.getX(0)));
    boolean canTurn=sequence!=null&&!sequence.get(at).video;
    if(code==MotionEvent.ACTION_POINTER_UP){
     setRotation(0);
     if(pinching){
      pinching=false;
      // The last part of a quick turn may arrive with the lift itself.
      if(canTurn)pose.twist(angle,span);
      int turn=canTurn?pose.quarterTurn(dp(28)):0;
      if(turn!=0)orient(turn,false);
      else if(pose.dismiss(false))returnToGrid();
      else if(pose.scale<1.02f)zoomTo(1,0,0);
     }
     return true;
    }
    if(!pinching){
     twistScale=pose.scale;twistX=pose.x;twistY=pose.y;
     pose.beginTwist(angle,span);
     stopTween();dragging=false;pinching=true;pose.begin(span,x,y);
     chrome(chromeHidden,false);backdrop(pose.reveal());
    }else if(code==MotionEvent.ACTION_MOVE){
     if(canTurn)pose.twist(angle,span);
     if(canTurn&&pose.turning(dp(28))){
      pose.scale=twistScale;pose.x=twistX;pose.y=twistY;
      setRotation(pose.previewAngle());
     }else pose.pinch(span,x,y);
     adjust();backdrop(pose.reveal());
    }
    return true;
   }
   if(multi){
    if(code==MotionEvent.ACTION_UP&&tween==null&&pose.scale<1)zoomTo(1,0,0);
    return true;
   }
   float dx=e.getX()-downX,dy=e.getY()-downY;
   if(code==MotionEvent.ACTION_MOVE&&!dragging&&!lifting&&tween==null&&pose.scale==1
     &&stage.motion.mode==PageMotion.WAIT&&PhotoFilter.lift(dx,dy,stage.slop)){
    lifting=true;stage.motion.mode=PageMotion.BLOCKED;
    MotionEvent cancel=MotionEvent.obtain(e);cancel.setAction(MotionEvent.ACTION_CANCEL);
    gesture.onTouchEvent(cancel);cancel.recycle();
   }
   if(lifting){
    setTranslationY(-Math.min(dp(48),Math.max(0,-dy)*.32f));
    if(code==MotionEvent.ACTION_UP){
     lifting=false;animate().translationY(0).setDuration(175).start();
     if(PhotoFilter.reveal(-dy,getHeight(),getResources().getDisplayMetrics().density))showInfo();
    }
    return true;
   }
   if(code==MotionEvent.ACTION_MOVE&&!dragging&&tween==null&&pose.scale==1&&stage.motion.mode==PageMotion.WAIT
      &&dy>stage.slop&&dy>Math.abs(dx)*1.25f){
    dragging=true;stage.motion.mode=PageMotion.BLOCKED;
    MotionEvent cancel=MotionEvent.obtain(e);cancel.setAction(MotionEvent.ACTION_CANCEL);
    gesture.onTouchEvent(cancel);cancel.recycle();
   }
   if(dragging){
    float depth=Math.max(1,getHeight()*.48f);
    float travel=resumedDrag?dy:Math.max(0,dy-stage.slop);
    float fraction=PhotoMotion.clamp((resumedDrag?grabReveal:0)+travel/depth,0,1);
    pose.scale=resumedDrag?PhotoMotion.clamp(grabScale-travel*.4f/depth,PhotoMotion.MIN,1):1-fraction*.4f;
    pose.y=(resumedDrag?grabY:0)+travel*.77f;
    pose.x=(resumedDrag?grabX:0)+dx*.55f;
    adjust();backdrop(fraction);
    if(code==MotionEvent.ACTION_UP){
     float speed=0;
     if(stage.tracker!=null){stage.tracker.computeCurrentVelocity(1000);speed=stage.tracker.getYVelocity();}
     float distance=pose.y/.77f;
     boolean flick=travel>dp(34)&&speed>dp(1200);
     if(flick||distance>Math.min(dp(116),getHeight()*.18f)&&speed>-dp(720))returnToGrid();
     else zoomTo(1,0,0);
    }
    return true;
   }
   gesture.onTouchEvent(e);return true;
  }
 }
 void release(){
  if(controls!=null){
   viewerDock.removeView(controls);controls=null;viewerGeometry=-1;
   pause=audio=firstFrame=null;timeline=null;elapsed=totalTime=null;playShape=null;
   if(heartButton!=null)arrangeViewerActions();
  }
  handler.removeCallbacks(tick);
  if(video!=null){video.close();video=null;}
  if(player!=null){MediaPlayer p=player;player=null;media.execute(()->{try{p.release();}catch(Exception ignored){}});}
 }
 Motion.Playback playShape;
 long playbackNotice;
 final Runnable tick=new Runnable(){
  public void run(){
   if(player==null)return;
   try{
    int position=player.getCurrentPosition();
    if(!timeline.isPressed()){timeline.setProgress(position);elapsedTime(position);}
    if(playShape!=null)playShape.set(player.isPlaying(),(float)position/Math.max(1,timeline.getMax()));
    long now=SystemClock.elapsedRealtime();
    if(video!=null&&foreground&&player.isPlaying()&&now-playbackNotice>60000){
     playbackNotice=now;
     String tag=video.x.key();
     jobs.execute(()->{try{new Wireless(Main.this).send(vault.address(),"wake/playing",
       new JSONObject().put("tag",tag).put("position",position));}catch(Exception ignored){}});
    }
    handler.postDelayed(this,400);
   }catch(Exception ignored){}
  }
 };
 Vault.Item retryClip;
 void compatible(Vault.Item x){
  int serial=++epoch;
  retryClip=null;action.setEnabled(false);
  loadingMessage("电脑正在转换这段视频，原件会保留…");
  media.execute(()->{
   try{
    if(epoch!=serial)return;
    byte[] clip=vault.get("compat/"+x.key(),16*1024*1024);
    ui(()->{
     if(epoch!=serial)return;
     action.setEnabled(true);
     if(foreground&&stage.idle())play(x,clip);else display(at);
    });
   }catch(Exception e){
    ui(()->{if(epoch==serial){display(at);message(reason(e));}});
   }
  });
 }
 void playbackFailed(Vault.Item x,boolean converted){
  display(at);
  if(!converted&&x.phoneMovie()){
   retryClip=x;viewerAction("兼容播放","filmPlay");
   message("手机未能直接播放，可让电脑临时转换这段视频");
  }else message("视频读取失败，请检查连接或在电脑上播放");
 }
 int clockSecond=-1;
 String mediaTime(int sec){
  return (sec/60)+":"+(sec%60<10?"0":"")+sec%60;
 }
 void elapsedTime(int ms){
  int sec=Math.max(0,ms/1000);
  if(elapsed==null||sec==clockSecond)return;
  clockSecond=sec;
  elapsed.setText(mediaTime(sec));
 }
 void playbackBar(int serial){
  controls=row(false);pad(controls,6,0);
  pause=new ImageButton(this);pause.setPadding(0,0,0,0);
  pause.setScaleType(ImageView.ScaleType.CENTER);
  playShape=new Motion.Playback(this);pause.setImageDrawable(playShape);
  playbackState("暂停",true);pause.setEnabled(false);
  pause.setOnClickListener(v->{
   if(player==null||epoch!=serial)return;
   try{
    if(player.isPlaying()){player.pause();playbackState("播放",false);}
    else{player.start();playbackState("暂停",true);}
   }catch(IllegalStateException ignored){}
  });
  firstFrame=new ImageButton(this);firstFrame.setPadding(0,0,0,0);firstFrame.setScaleType(ImageView.ScaleType.CENTER);
  firstFrame.setContentDescription("返回首帧");firstFrame.setTooltipText("返回首帧");
  firstFrame.setOnClickListener(v->{if(epoch==serial&&sequence!=null)display(at);});
  elapsed=text("",12,fg,false);elapsed.setMaxLines(1);elapsed.setGravity(Gravity.CENTER);
  elapsed.setTypeface(Typeface.MONOSPACE);clockSecond=-1;elapsedTime(0);
  add(controls,elapsed,-2,dp(48),0,0);
  timeline=new SeekBar(this);timeline.setEnabled(false);timeline.setContentDescription("播放进度");
  add(controls,timeline,0,dp(48),1,0);
  audio=new ImageButton(this);audio.setPadding(0,0,0,0);audio.setScaleType(ImageView.ScaleType.CENTER);
  totalTime=text("0:00",12,muted,false);totalTime.setMaxLines(1);totalTime.setGravity(Gravity.CENTER);
  totalTime.setTypeface(Typeface.MONOSPACE);add(controls,totalTime,-2,dp(48),0,0);
  audio.setEnabled(false);
  audio.setOnClickListener(v->{
   if(player==null||epoch!=serial)return;
   boolean enable=!audio.isSelected();
   try{player.setVolume(enable?1f:0f,enable?1f:0f);soundState(enable);}catch(IllegalStateException ignored){}
  });
  viewerDock.addView(controls,0,new LinearLayout.LayoutParams(-1,dp(48)));arrangeViewerActions();styleViewer();
  timeline.setOnSeekBarChangeListener(new SeekBar.OnSeekBarChangeListener(){
   public void onProgressChanged(SeekBar b,int v,boolean u){if(u&&timeline==b)elapsedTime(v);}
   public void onStartTrackingTouch(SeekBar b){}
   public void onStopTrackingTouch(SeekBar b){if(player!=null&&timeline==b&&b.isEnabled())try{player.seekTo(b.getProgress());}catch(IllegalStateException ignored){}}
  });
 }
 void play(Vault.Item x){play(x,null);}
 void play(Vault.Item x,byte[] clip){
  if(controls!=null){display(at);return;}
  final int serial=++epoch;
  stage.clearPages();filmOpen=false;refreshFilm();
  viewerGeometry=-1;
  loadingMessage("正在连接电脑…");
  TextureView screen=new TextureView(this);
  stage.addView(screen,new FrameLayout.LayoutParams(-1,-1,Gravity.CENTER));
  playbackBar(serial);
  // Scrubbing and playback controls are siblings of this surface and keep their own touches.
  GestureDetector gestures=new GestureDetector(this,new GestureDetector.SimpleOnGestureListener(){
   public boolean onDown(MotionEvent e){return true;}
   public boolean onSingleTapUp(MotionEvent e){if(epoch==serial)chrome(!chromeHidden,true);return true;}
   public boolean onFling(MotionEvent a,MotionEvent b,float vx,float vy){
    if(epoch!=serial||a==null||Math.abs(vx)<Math.abs(vy)*1.4f||Math.abs(b.getX()-a.getX())<dp(36))return false;
    chrome(false,false);stage.step(vx<0?1:-1);return true;
   }
  });
  screen.setOnTouchListener((v,e)->gestures.onTouchEvent(e));
  screen.setSurfaceTextureListener(new TextureView.SurfaceTextureListener(){
   public void onSurfaceTextureAvailable(SurfaceTexture t,int w,int h){
    if(epoch!=serial)return;
    try{
     MediaPlayer p=player=new MediaPlayer();
     Surface s=new Surface(t);p.setSurface(s);s.release();
     video=vault.new Video(x,clip);p.setDataSource(video);
     p.setOnPreparedListener(mp->{
      if(epoch!=serial||mp!=player)return;
      online=true;deck.invalidatePage(4);mp.setVolume(0f,0f);audio.setEnabled(true);fit(screen,mp);
      timeline.setMax(mp.getDuration());totalTime.setText(mediaTime(Math.max(0,mp.getDuration()/1000)));timeline.setEnabled(true);pause.setEnabled(true);
      message("");mp.start();handler.post(tick);
     });
     p.setOnCompletionListener(mp->{if(mp==player){playbackState("重播",false);elapsedTime(mp.getDuration());}});
     p.setOnErrorListener((mp,a,b)->{if(epoch==serial&&player==mp)playbackFailed(x,clip!=null);return true;});
     p.prepareAsync();
    }catch(Exception e){if(epoch==serial)playbackFailed(x,clip!=null);}
   }
   public void onSurfaceTextureSizeChanged(SurfaceTexture t,int w,int h){if(player!=null&&pause.isEnabled())fit(screen,player);}
   public void onSurfaceTextureUpdated(SurfaceTexture t){}
   public boolean onSurfaceTextureDestroyed(SurfaceTexture t){return true;}
  });
 }
 void fit(TextureView v,MediaPlayer p){
  float w=p.getVideoWidth(),h=p.getVideoHeight();if(w<=0||h<=0)return;
  float f=Math.min(v.getWidth()/w,v.getHeight()/h);
  Matrix m=new Matrix();m.setScale(f*w/v.getWidth(),f*h/v.getHeight(),v.getWidth()/2f,v.getHeight()/2f);v.setTransform(m);
 }
 protected void onPause(){try{if(player!=null&&pause!=null&&pause.isEnabled()&&player.isPlaying()){player.pause();playbackState("播放",false);}}catch(IllegalStateException ignored){}super.onPause();}
 public void onTrimMemory(int level){
  super.onTrimMemory(level);
  if(level>=TRIM_MEMORY_RUNNING_LOW){
   gridChoices=null;if(activeCard==null)backupPanel=null;
   cache.trimToSize(cache.maxSize()/3);tiles.trimToSize(tiles.maxSize()/3);microTiles.trimToSize(microTiles.maxSize()/3);
  }
  if(level>=TRIM_MEMORY_BACKGROUND&&vault!=null&&!images.isShutdown())images.execute(vault::closeTiles);
 }
 protected void onStop(){
  if(opening!=null)opening.dismiss(false);
  movement.stopUnfold();
  if(updater!=null)updater.stop();
  releaseCards();
  pausedPreviews=true;
  unregisterReceiver(clockChange);handler.removeCallbacks(dayTick);
  if(grid!=null)((PinchGrid)grid).endDrag(true);if(spaceTask!=null)spaceTask.stopped=true;clearReview();foreground=false;handler.removeCallbacks(reconnect);
  if(cm!=null&&callback!=null)try{cm.unregisterNetworkCallback(callback);}catch(Exception ignored){}
  if(vault!=null&&!busy)vault.tunnel.stop();super.onStop();
 }

 protected void onDestroy(){if(opening!=null)opening.dismiss(false);if(assistantDock!=null)assistantDock.reset();releaseCards();handler.removeCallbacks(checkAppearance);if(vault!=null)vault.tunnel.stop();if(sectionDialog!=null)sectionDialog.dismiss();
  if(spacePopup!=null)spacePopup.dismiss();
  if(viewer!=null){epoch++;release();viewer.dismiss();}
  clearPreviews();if(grid instanceof PinchGrid)((PinchGrid)grid).resetZoom();
  jobs.shutdownNow();images.shutdownNow();media.shutdown();super.onDestroy();}


 Guide guide;
 void tour(){
  if(guide!=null)return;
  if(selection.active||viewer!=null||activeCard!=null||busy){toast("请先结束当前操作再打开教程");return;}
  search.clearFocus();
  getSystemService(android.view.inputmethod.InputMethodManager.class).hideSoftInputFromWindow(root.getWindowToken(),0);
  guide=new Guide();
  root.setImportantForAccessibility(View.IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS);
  root.setDescendantFocusability(ViewGroup.FOCUS_BLOCK_DESCENDANTS);
  addContentView(guide,new ViewGroup.LayoutParams(-1,-1));
 }
 void endTour(){
  if(guide!=null){Guide old=guide;guide=null;root.setImportantForAccessibility(old.accessibility);root.setDescendantFocusability(old.focusMode);old.finishTour();if(old.getParent() instanceof ViewGroup)((ViewGroup)old.getParent()).removeView(old);}
 }
 @Override public void onBackPressed(){if(guide!=null){if(guide.current!=null)guide.showTopics();else endTour();return;}if(deck.slot==HomeSwipe.AI&&deck.assistant!=null&&deck.assistant.editing>=0&&!deck.assistant.busy&&!deck.assistant.waiting){deck.assistant.endEdit(true);return;}if(activeCard!=null)activeCard.close();else if(closingCard!=null)closingCard.remove();else if(selection.active)stopSelection();else if(find.getVisibility()==View.VISIBLE){if(!((SearchTray)find).closing)searchPanel();}else if(deck.detail>=0)deck.open(deck.detail);else if(deck.slot!=home()||deck.mainGrid()&&tab!=(home()==3?6:0))deck.open(home());else super.onBackPressed();}
 class Guide extends FrameLayout{
  int step;
  final int accessibility=root.getImportantForAccessibility(),focusMode=root.getDescendantFocusability();
  int previousScreen=deck.current();
  int previousScroll=deck.pages[4] instanceof ScrollView?deck.pages[4].getScrollY():0;
  final class Tip {
   final int screen;
   final String title,description;
   final java.util.function.Supplier<View> target;
   Tip(int screen,String title,String description,java.util.function.Supplier<View> target){
    this.screen=screen;this.title=title;this.description=description;this.target=target;
   }
  }
  View tagged(int screen,String tag){
   View v=deck.pages[screen];return v==null?null:v.findViewWithTag(tag);
  }
  View filterTarget(){return photoHeader?coverFilter:extra;}
  final Tip[] tips;
  Tip timeTip;
  final View spotlight=new View(Main.this),barrier=new View(Main.this);
  int albumStart=-10,viewerStart=-10;
  boolean picked,ownSelection,ownViewer,ownSearch;
  Vault.Item chosen;
  Tip searchStep;
  // Mount the actual form body in this activity, below the input shield. Never show a second window.
  final FrameLayout sheet=new FrameLayout(Main.this);
  final java.util.Map<Tip,Runnable> panels=new java.util.IdentityHashMap<>();
  void mount(View content){
   if(content.getParent() instanceof ViewGroup)((ViewGroup)content.getParent()).removeView(content);
   sheet.addView(content,new FrameLayout.LayoutParams(-1,-2));
   sheet.setVisibility(VISIBLE);
  }
  void scrollPanel(View content){
   ScrollView sc=new ScrollView(Main.this);sc.addView(content);mount(sc);
  }
  void dialogBody(AlertDialog d){
   ViewGroup host=d.findViewById(android.R.id.content);
   mount(host.getChildAt(0));
  }
  void inside(ArrayList<Tip> list,String title,String help,Runnable bind){
   Tip tip=new Tip(list.get(list.size()-1).screen,title,help,()->sheet);
   list.add(tip);panels.put(tip,bind);
  }
  void practice(){
   if(step<0||hole.isEmpty())return;
   if(step==albumStart+1&&chosen!=null&&ownSelection){
    selection.toggle(chosen.tag);picked=selection.has(chosen.tag);refreshSelection();
    String feedback=picked?"已选中 1 张。再点可取消，或点「下一步」。":tips[step].description;
    body.setText(feedback);announceForAccessibility(feedback);
   }else next.performClick();
  }
  Vault.Item usable(List<Vault.Item> items){
   for(Vault.Item x:items)if(!x.video&&!suspect(x))return x;
   return null;
  }
  View activeCell(){
   if(chosen==null)return null;
   photoTarget(); // also measures the unobstructed viewport
   return grid.findViewWithTag(chosen);
  }
  void choosePhoto(){
   if(chosen!=null&&shown.contains(chosen))return;
   View v=photoTarget();
   chosen=v==null?null:(Vault.Item)v.getTag();
   if(chosen==null||suspect(chosen))chosen=usable(shown);
   if(chosen!=null&&v==null)revealPhoto(shown.indexOf(chosen));
  }
  void showToolbar(int i,int last){
   choosePhoto();
   if(chosen==null)return;
   if(!selection.active){startSelection(-1);ownSelection=selection.active;}
   if(!ownSelection)return;
   picked=i>albumStart+1||i==albumStart+1&&last==albumStart+2;
   if(selection.has(chosen.tag)!=picked)selection.toggle(chosen.tag);
   refreshSelection();
   if(i==albumStart+3)dialogBody(new Books(Main.this).picker(java.util.Collections.singletonList(chosen.id)));
  }
  void showViewer(){
   if(ownViewer)return;
   choosePhoto();if(chosen==null)return;
   // Bind only the gallery's local preview. Never run the viewer's original/video actions.
   sequence=shown;at=shown.indexOf(chosen);chromeHidden=false;reveal=0;
   buildViewer();ownViewer=true;styleViewer();
   viewerBody.setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS);
   viewerBody.setDescendantFocusability(FOCUS_BLOCK_DESCENDANTS);
   addView(viewerBody,0,new FrameLayout.LayoutParams(-1,-1));
   photo=preview(at);stage.position();caption();
  }
  void clearStep(boolean keepSelection,boolean keepViewer){
   sheet.setVisibility(GONE);sheet.removeAllViews();
   if(ownSearch){hideSearch();ownSearch=false;}
   if(ownSelection&&!keepSelection){stopSelection();ownSelection=false;picked=false;}
   if(ownViewer&&!keepViewer){
    removeView(viewerBody);filmGeneration++;stage.clearPages();sequence=null;
    clearViewerViews();ownViewer=false;
   }
   if(!keepSelection&&!keepViewer)chosen=null;
   if(spacePopup==null){spaceStatus=null;reviewButton=null;reportDetails=null;}
  }
  void newBook(){dialogBody(new Books(Main.this).createDialog(java.util.Collections.emptyList()));}
  void lessons(ArrayList<Tip> list){
   group(list,"加入相册","albumAdd");
   boolean photos=usable(vault.list)!=null;
   if(photos){
    albumStart=list.size();
    list.add(new Tip(0,"打开多选","点右上角的四角勾。这里的选择只在教程中有效。",()->chooseButton));
    list.add(new Tip(0,"挑一张照片","点亮起的照片，看看左上角的勾。也可以点「下一步」自动选好。",this::activeCell));
    list.add(new Tip(0,"打开相册列表","点底部的「加入相册」。平时可以长按照片，滑过其他照片连续选择。",()->selectionBottom.findViewWithTag("addBook")));
    list.add(new Tip(0,"选一本相册",new Books(Main.this).all().isEmpty()?"还没有普通相册。点「新建相册」即可创建并加入。文件夹不会出现在这里。":"点已有的普通相册就会加入。也可以新建。教程中不会保存。",()->sheet));
    list.add(new Tip(1,"在哪里查看","正式加入后，在「相册」里点相册封面查看。原件位置不变，本次没有写入。",()->destination(1)));
   }else{
    list.add(new Tip(4,"先准备照片","这里还没有可演示的普通照片。可从电脑同步预览，或在管理页导入离线包。",()->tagged(4,"guideconnect")));
    list.add(new Tip(1,"也可以先建空相册","点右上角的新建图标。以后选中照片，点底部「加入相册」再选它。",()->tagged(1,"albumCreate")));
    inside(list,"给相册起名","输入名称后点新建。教程不会创建相册。",this::newBook);
   }
   group(list,"浏览与导航","grid");
   if(Integer.bitCount(homePages)>1)list.add(new Tip(0,"快速切换页面","轻点底栏可以切换页面。也可以长按图标，沿底栏左右滑动，松手打开高亮的页面。",()->filters));
   list.add(new Tip(0,"一屏看更多照片","双指在不同照片上捏合，按月或按年浏览。张开双指放大。也可以在「照片布局」里选列数和排列方式。",()->photoHeader?coverFilter:colButton));
   if(!vault.list.isEmpty())list.add(timeTip=new Tip(0,"快速跳到某个月","照片跨月时，滚动就能看到右侧时间线。上下拖动滑块，找到月份后松手。",()->months));
   list.add(new Tip(4,"自定义底栏","照片、相册和管理始终保留。「页面显示」里可以开关人物、保留和 AI。主题和明暗也在管理页调整。",()->tagged(4,"guidepages")));
   inside(list,"决定底栏显示什么","上方是底栏预览。正式使用时，打开需要的页面，再点「保存」。",()->mount(pageSettingsCard().card));
   group(list,visiblePage(HomeSwipe.AI)?"搜索与 AI":"搜索与筛选","search");
   list.add(new Tip(0,"用日期或地点找照片","点放大镜，试着输入「杭州 2024年4月」。没有结果时先去掉地点，看看这个月拍了什么。",()->photoHeader?coverSearch:findButton));
   list.add(searchStep=new Tip(0,"切换检索方式","输入日期或地点就能查找。想按画面内容找图，点「搜画面」。",()->find));
   list.add(new Tip(0,"只记得画面怎么办","先连上电脑。打开搜索，选「搜画面」，输入「海边的日落」。没找到就试试「海边」。",()->photoHeader?coverSearch:findButton));
   list.add(new Tip(0,"只看收藏或视频","点这里，选「个人收藏」或「视频」。隐藏的截屏也可以从这里的「截屏」找回。",this::filterTarget));
   inside(list,"找回隐藏的截屏","在「浏览照片」里点「截屏」，就能找回主图库隐藏的截图。",()->collections(this));
   if(visiblePage(HomeSwipe.AI))list.add(new Tip(0,"用 AI 挑照片","在电脑授权后，打开 AI 试着说「帮我挑几张海边的照片」。点推荐图看大图，长按排除。使用外部模型可能收费。",()->destination(HomeSwipe.AI)));
   group(list,"大图与视频","screen");
   if(!photos){
    list.add(new Tip(4,"先同步照片预览","当前没有适合演示的普通照片。连接电脑同步预览后，再回来学习看图手势。",()->tagged(4,"guideconnect")));
   }else{
   list.add(new Tip(0,"看大图和视频","轻点照片打开大图，左右滑动换片，下拉回到列表。带播放标记的是视频，播放电脑上的视频需要先连接电脑。",this::photoTarget));
   viewerStart=list.size();
   list.add(new Tip(0,"展开底片","点右下角的胶片图标展开底片，再点一次收起。左右滑动大图也能换片。",()->filmButton));
   list.add(new Tip(0,"拖动底片快速翻找","点小图直接跳转，或按住左右拖，看到想找的照片就松手。",()->film));
   list.add(new Tip(0,"收藏当前照片","轻点下方的爱心，图标亮起表示已经收藏。回到照片页，打开筛选，选「个人收藏」就能找到它。",()->heartButton));
   list.add(new Tip(0,"查看拍摄信息","点右上角的信息图标查看日期和所在相册。也可以先用双指捏合还原照片，再向上滑。",()->infoButton));
   list.add(new Tip(0,"检查增强前后的差别","在电脑授权手机助手后，点这根魔法棒。先预览，双指张开放大对比。确认保存后，增强版会存到电脑，原图保留。",()->enhanceButton));
   }
   group(list,visiblePage(2)?"相册与人物":"我的相册","pages");
   list.add(new Tip(1,"找相册","点放大镜，输入相册名、目录、文件名或拍摄地点和日期，例如“杭州 2024年4月”。再点一次放大镜，收起搜索并显示全部封面。",()->tagged(1,"toggleSearch")));
   list.add(new Tip(1,"新建相册","点右上角的文件夹加号可以先建一个空相册。也可以先选照片，再点「加入相册」。原文件的位置不变。",()->tagged(1,"albumCreate")));
   inside(list,"给相册起名","填好名称点「新建」。选中照片后，点「加入相册」就能找到它。",this::newBook);
   list.add(new Tip(1,"排列与同步","点更多，调整封面列数或同步相册。首次同步需要先在电脑「连接手机」里允许相册同步。",()->tagged(1,"albumOptions")));
   if(visiblePage(2))list.add(new Tip(1,"按人物浏览","点「人物」按人名查找，点头像看照片。需要改名或纠正分组时，在电脑的人物页操作。",()->destination(2)));
   group(list,"证件与清理","lock");
   list.add(new Tip(0,"遮挡证件","点这里，开启「遮挡疑似证件缩略图」。列表里的证件会换成人像图标。它只遮住预览，点开仍能看原图。",this::filterTarget));
   if(visiblePage(3))list.add(new Tip(0,"取消保留","打开「保留」，选择照片后点「取消保留」。原件还在，但以后释放空间时可能被选中。",()->destination(3)));
   if(visiblePage(3))list.add(new Tip(4,"移出误判的证件","在「疑似证件」里选中误判项，点「取消保留」。这会解除手机清理保护，不改电脑的证件分类。",()->tagged(4,"guidedocuments")));
   list.add(new Tip(4,"释放空间前先核对","核对电脑备份，留意证件。系统确认后，所选手机原件将永久删除。",()->tagged(4,"guidespace")));
   inside(list,"先检查，再选择","确认电脑备份后再选清理范围。教程不会检查、申请权限或删除原件。",()->dialogBody(spaceForm()));
   list.add(new Tip(4,"跨设备删除同步","用数据线连接电脑，在电脑「相册管理」中发起跨设备删除同步。手机长按预览，核对后再交给系统确认。保留项会跳过。",()->destination(4)));
   group(list,"连接与备份","wifi");
   list.add(new Tip(4,"连接电脑","电脑打开「连接手机」，开启「无线看原图」。再点手机上方的「连接电脑」，填入电脑显示的地址和配对码。",()->tagged(4,"guideconnect")));
   inside(list,"核对连接状态",vault.token().isEmpty()?"填电脑显示的地址和 8 位配对码，再点「配对并同步」。":"已配对时可直接更新离线预览。要换电脑，点右上角更多。",()->mount(connectionPage(new Dialog(Main.this,albumTheme()))));
   list.add(new Tip(4,"备份手机原件","电脑先开启 Wi-Fi 备份接收。手机点「Wi-Fi 增量备份」，再点「立即上传」。传完后手机里的原件还在。",()->tagged(4,"guidebackup")));
   inside(list,"选好上传范围","选择是否排除截屏或微信图片，再点「立即上传」。本次不会上传或修改设置。",()->{
    Wireless.Panel panel=new Wireless(Main.this).new Panel();panel.bind();mount(panel.window.card);
   });
   list.add(new Tip(4,"无线更新应用","电脑「连接手机」里点「发送更新」，手机打开管理，下载后按系统提示安装。也可以点这里主动检查。",()->tagged(4,"appUpdate")));
   list.add(new Tip(4,"核对版本","这里显示当前版本或更新进度。只有发现新版时才会弹出下载提示，教程不会联网检查。",()->tagged(4,"appUpdate")));
   list.add(new Tip(4,"导入离线包","已有电脑导出的离线包时，点这里选取文件，导入后可离线浏览预览。",()->tagged(4,"guideoffline")));
  }
  final LinearLayout card=row(true),menu=row(true),copy=row(true),nav=row(false);
  final ScrollView scroll=new ScrollView(Main.this);
  final TextView counter=text("",13,muted,false),heading=text("",20,fg,true),body=text("",15,fg,false),prev,next,chapter;
  final TextView title=text("使用教程",20,fg,true);
  final class Topic{
   final String name,icon;
   final int start;
   int end;
   Topic(String name,String icon,int start){this.name=name;this.icon=icon;this.start=start;}
  }
  final ArrayList<Topic> topics=new ArrayList<>();
  Topic current;
  void group(ArrayList<Tip> list,String name,String icon){
   if(!topics.isEmpty())topics.get(topics.size()-1).end=list.size();
   topics.add(new Topic(name,icon,list.size()));
  }
  Guide(){
   super(Main.this);setClickable(true);setWillNotDraw(false);
   ArrayList<Tip> list=new ArrayList<>();
   lessons(list);
   tips=list.toArray(new Tip[0]);
   topics.get(topics.size()-1).end=tips.length;
   setMotionEventSplittingEnabled(false);
   sheet.setClipToOutline(true);sheet.setDescendantFocusability(FOCUS_BLOCK_DESCENDANTS);
   GradientDrawable paper=new GradientDrawable();
   paper.setCornerRadius(dp(16));paper.setColor(surface|0xff000000);
   sheet.setBackground(paper);sheet.setVerticalScrollBarEnabled(false);
   sheet.setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS);
   sheet.setVisibility(GONE);addView(sheet);
   // Clicks, gestures and keyboard focus terminate above the live controls, even during layout changes.
   barrier.setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_NO);
   barrier.setOnClickListener(v->endTour());addView(barrier,-1,-1);
   spotlight.setOnClickListener(v->practice());
   addView(spotlight);
   card.setBackgroundColor(Color.TRANSPARENT);pad(card,16,12);
   LinearLayout top=row(false);
   add(top,title,0,-2,1,4);
   chapter=button("",false,this::showTopics);
   chapter.setBackgroundColor(Color.TRANSPARENT);chapter.setTextSize(14);pad(chapter,10,5);chapter.setMaxLines(2);
   chapter.setEllipsize(TextUtils.TruncateAt.END);
   add(top,chapter,-2,-2,0,0);
   counter.setGravity(Gravity.CENTER);
   add(top,counter,0,-2,1,0);
   TextView skip=button("",false,Main.this::endTour);skip.setContentDescription("退出教程");Ui.symbol(Main.this,skip,"close");
   add(top,skip,-2,-2,0,0);card.addView(top);
   pad(heading,0,4);copy.addView(heading);body.setLineSpacing(dp(3),1);copy.addView(body);
   copy.setPadding(dp(4),0,dp(4),dp(12));
   TextView hint=text("点亮起的地方试一试，或点「下一步」看演示。不会改动照片。",14,muted,false);pad(hint,5,10);
   for(Topic topic:topics){
    LinearLayout link=row(false);link.setMinimumHeight(dp(50));pad(link,6,7);
    link.addView(Ui.icon(Main.this,topic.icon,20,green),dp(22),dp(22));
    TextView label=text(topic.name,16,fg,false);pad(label,12,0);
    add(link,label,0,-2,1,0);
    link.addView(text((topic.end-topic.start)+" 步",13,muted,false));
    add(link,Ui.icon(Main.this,"next",15,muted),dp(16),dp(16),0,4);
    link.setBackground(touchSurface(Color.TRANSPARENT,14));
    link.setOnClickListener(v->page(topic.start));menu.addView(link,-1,-2);
   }
   menu.addView(hint);
   scroll.setOverScrollMode(OVER_SCROLL_IF_CONTENT_SCROLLS);
   add(card,scroll,-1,-2,1,0);
   prev=button("上一步",false,()->{if(step==current.start)showTopics();else page(step-1);});
   next=button("下一步",true,()->{if(step+1==current.end)showTopics();else page(step+1);});
   prev.setBackgroundColor(Color.TRANSPARENT);pad(prev,7,8);
   prev.setTextSize(14);next.setTextSize(14);pad(next,19,9);
   add(nav,prev,-2,-2,0,1);add(nav,new View(Main.this),0,1,1,0);
   add(nav,next,-2,-2,0,2);card.addView(nav);
   card.setClickable(true);addView(card);
   showTopics();
  }
  void showTopics(){
   if(guide==this)months.guide(false);
   clearStep(false,false);current=null;step=-1;
   title.setVisibility(VISIBLE);counter.setVisibility(GONE);chapter.setVisibility(GONE);nav.setVisibility(GONE);
   scroll.removeAllViews();scroll.addView(menu);scroll.scrollTo(0,0);
   requestLayout();invalidate();announceForAccessibility("使用教程，选择要了解的功能");
  }
  void finishTour(){
   clearStep(false,false);
   months.guide(false);
   if(deck.current()!=previousScreen)deck.open(previousScreen);
   if(previousScreen==4&&deck.pages[4] instanceof ScrollView)deck.pages[4].scrollTo(0,previousScroll);
  }
  void page(int i){
   if(i<0||i>=tips.length)return;
   int last=step;step=i;
   for(Topic topic:topics)if(i>=topic.start&&i<topic.end){current=topic;break;}
   Tip tip=tips[i];
   boolean selecting=albumStart>=0&&i>albumStart&&i<=albumStart+3;
   boolean viewing=viewerStart>=0&&i>=viewerStart&&i<viewerStart+5;
   clearStep(selecting,viewing);
   if(guide==this){
    if(deck.current()!=tip.screen)deck.open(tip.screen);
    months.guide(tip==timeTip);
    if(selecting)showToolbar(i,last);
    if(viewing){
     showViewer();
     if(ownViewer){filmOpen=i==viewerStart+1;refreshFilm();}
    }
    if(tip==searchStep){ownSearch=true;((SearchTray)find).reset();find.setVisibility(VISIBLE);searchStyle(true);}
    Runnable bind=panels.get(tip);if(bind!=null)bind.run();
   }
   title.setVisibility(GONE);counter.setVisibility(VISIBLE);chapter.setVisibility(VISIBLE);nav.setVisibility(VISIBLE);
   if(copy.getParent()!=scroll){scroll.removeAllViews();scroll.addView(copy);}
   counter.setText((i-current.start+1)+" / "+(current.end-current.start));
   chapter.setText(current.name);Ui.end(Main.this,chapter,"down");chapter.setContentDescription(current.name+"，切换教程");
   spotlight.setContentDescription("练习，"+tip.title);
   String help=tip.description;
   if((selecting||viewing)&&chosen==null)help="当前列表没有可供演示的普通照片。请先同步预览，或取消筛选后再试。";
   else if(viewing&&i<=viewerStart+1&&sequence.size()<2)help="当前只有一项。有多张照片时，点大图右下角的胶片图标，就能展开底片换片。";
   else if(viewing&&i==viewerStart+4&&enhanceButton.getVisibility()!=VISIBLE)help="当前是增强版。请打开未增强的普通照片查看魔法棒。";
   heading.setText(tip.title);body.setText(help);scroll.scrollTo(0,0);
   prev.setText(i==current.start?"选章节":"上一步");next.setText(i+1==current.end?"完成本章":"下一步");
   requestLayout();invalidate();announceForAccessibility(tip.title+"。"+help);
  }
  final RectF inset=new RectF();
  final RectF hole=new RectF(),bounds=new RectF(),visibleGrid=new RectF();
  final Rect clip=new Rect(),viewport=new Rect();
  final Point origin=new Point();
  final Path mask=new Path(),outline=new Path(),arrow=new Path(),bubble=new Path();
  final Paint paint=new Paint(Paint.ANTI_ALIAS_FLAG);
  // Also follow translations and scroll offsets that do not request a layout.
  final ViewTreeObserver.OnPreDrawListener follow=()->{place(false);return true;};
  @Override protected void onAttachedToWindow(){
   super.onAttachedToWindow();getViewTreeObserver().addOnPreDrawListener(follow);
  }
  @Override protected void onDetachedFromWindow(){
   getViewTreeObserver().removeOnPreDrawListener(follow);super.onDetachedFromWindow();
  }
  boolean rect(View v,RectF out){
   out.setEmpty();
   if(v==null||!v.isShown()||v.getAlpha()<.5f||!v.getGlobalVisibleRect(clip))return false;
   clip.offset(-origin.x,-origin.y);
   out.set(clip);return !out.isEmpty();
  }
  // The management list draws under the floating dock. Bring the whole row into view.
  void revealRow(View target){
   if(!(deck.pages[4] instanceof ScrollView)||!target.isLaidOut())return;
   ScrollView list=(ScrollView)deck.pages[4];
   if(!list.isShown())return;
   target.getDrawingRect(clip);list.offsetDescendantRectToMyCoords(target,clip);
   int margin=dp(6),end=list.getHeight()-list.getPaddingBottom()-margin;
   int y=list.getScrollY();
   if(clip.top<y+margin)list.scrollTo(0,clip.top-margin);
   else if(clip.bottom>y+end)list.scrollTo(0,clip.bottom-end);
  }
  View photoTarget(){
   if(!grid.isShown())return null;
   if(!rect(grid,visibleGrid))return null;
   visibleGrid.top+=grid.getPaddingTop();
   if(rect(strip,bounds))visibleGrid.top=Math.max(visibleGrid.top,bounds.bottom);
   if(pinned.isShown()){
    rect(pinned,bounds);visibleGrid.top=Math.max(visibleGrid.top,bounds.bottom-pinned.getPaddingBottom());
   }
   if(filters.isShown()){
    rect(filters,bounds);visibleGrid.bottom=Math.min(visibleGrid.bottom,bounds.top);
   }
   View best=null;
   float bestArea=0;
   for(int i=0;i<grid.getChildCount();i++){
    View row=grid.getChildAt(i);
    if(!(row instanceof ViewGroup))continue;
    ViewGroup cells=(ViewGroup)row;
    for(int j=0;j<cells.getChildCount();j++){
     View tile=cells.getChildAt(j);
     Object tag=tile.getTag();
     if(!(tag instanceof Vault.Item)||((Vault.Item)tag).video||suspect((Vault.Item)tag)||!tile.isShown())continue;
     rect(tile,bounds);
     if(bounds.isEmpty())continue;
     if(visibleGrid.contains(bounds)&&bounds.height()>=tile.getHeight()-1)return tile;
     if(bounds.intersect(visibleGrid)&&bounds.width()*bounds.height()>bestArea){
      bestArea=bounds.width()*bounds.height();best=tile;
     }
    }
   }
   return best;
  }
  void locate(){
   bounds.setEmpty();
   if(step<0)return;
   if(sheet.getVisibility()==VISIBLE){bounds.set(sheet.getLeft(),sheet.getTop(),sheet.getRight(),sheet.getBottom());return;}
   if(!getGlobalVisibleRect(viewport,origin))return;

   if(deck.current()!=tips[step].screen)return;
   View target=tips[step].target.get();
   if(target==null||!target.isShown()){bounds.setEmpty();return;}
   if(deck.current()==4&&target!=destination(4))revealRow(target);
   if(!rect(target,bounds))return;
   if(target==months){
    if(!months.revealed){bounds.setEmpty();return;}
    float x=bounds.right-dp(13),y=bounds.top+months.y(months.index);
    bounds.set(x-dp(9),y-dp(19),x+dp(9),y+dp(19));
   }else if(target.getTag() instanceof Vault.Item){
    if(!bounds.intersect(visibleGrid)||bounds.height()<Math.min(dp(16),target.getHeight()/2f)){
     bounds.setEmpty();return;
    }
   }
   if(!(target.getTag() instanceof Vault.Item))bounds.inset(-dp(2),-dp(2));
   if(!bounds.intersect(dp(1),dp(1),getWidth()-dp(1),getHeight()-dp(1)))bounds.setEmpty();
  }
  @Override protected void onLayout(boolean changed,int l,int t,int r,int b){place(true);}
  int clampInside(int start,int length,int size,float center){
   return Math.max(start,Math.min(start+length-size,Math.round(center-size/2f)));
  }
  Rect anchor(GuidePlacement a,int w,int h){
   int x=a.left+(a.width-w)/2,y=a.top+(a.height-h)/2;
   if(a.highlight){
    x=clampInside(a.left,a.width,w,hole.centerX());
    y=clampInside(a.top,a.height,h,hole.centerY());
    if(a.top>=hole.bottom)y=a.top;
    else if(a.top+a.height<=hole.top)y=a.top+a.height-h;
    else if(a.left>=hole.right)x=a.left;
    else x=a.left+a.width-w;
   }
   return new Rect(x,y,x+w,y+h);
  }
  void pointer(Rect card,int half){
   float x=hole.centerX(),y=hole.centerY();
   int pad=dp(30);
   if(card.top>=hole.bottom||card.bottom<=hole.top){
    boolean below=card.top>=hole.bottom;
    float edge=below?card.top+1:card.bottom-1;
    float middle=Math.max(card.left+pad,Math.min(x,card.right-pad));
    arrow.moveTo(middle-half,edge);arrow.lineTo(x,below?hole.bottom+dp(5):hole.top-dp(5));arrow.lineTo(middle+half,edge);
   }else{
    boolean right=card.left>=hole.right;
    float edge=right?card.left+1:card.right-1;
    float middle=Math.max(card.top+pad,Math.min(y,card.bottom-pad));
    arrow.moveTo(edge,middle-half);arrow.lineTo(right?hole.right+dp(5):hole.left-dp(5),y);arrow.lineTo(edge,middle+half);
   }
   arrow.close();
  }
  void place(boolean layout){
   int w=getWidth(),h=getHeight();
   if(w<=0||h<=0)return;
   if(layout)barrier.layout(0,0,w,h);
   if(layout&&ownViewer)viewerBody.layout(0,0,w,h);
   if(layout&&sheet.getVisibility()==VISIBLE){
    boolean side=w>=dp(540)&&w>h;
    int reserve=side?Math.min(dp(334),Math.max(dp(294),w-dp(230))):dp(36);
    int sw=Math.max(1,Math.min(dp(355),w-reserve));
    int cap=side?h-dp(48):h-dp(62)-lineHeight(183,58,103);
    sheet.measure(MeasureSpec.makeMeasureSpec(sw,MeasureSpec.EXACTLY),
                  MeasureSpec.makeMeasureSpec(Math.max(1,cap),MeasureSpec.AT_MOST));
    int sh=sheet.getMeasuredHeight();
    int x=side?(w-sw-reserve)/2:(w-sw)/2;
    int y=side?(h-sh)/2:Math.max(dp(18),(cap-sh)/2+dp(18));
    sheet.layout(x,y,x+sw,y+sh);
   }
   locate();
   GuidePlacement area=GuidePlacement.fit(w,h,(int)bounds.left,(int)bounds.top,(int)bounds.right,(int)bounds.bottom,
     dp(13),dp(19),dp(276),lineHeight(183,58,103));
   if(!area.highlight)bounds.setEmpty();
   if(!layout&&hole.equals(bounds))return;
   hole.set(bounds);
   spotlight.setImportantForAccessibility(hole.isEmpty()?IMPORTANT_FOR_ACCESSIBILITY_NO:IMPORTANT_FOR_ACCESSIBILITY_YES);
   spotlight.layout((int)hole.left,(int)hole.top,(int)hole.right,(int)hole.bottom);
   int width=Math.min(area.width,dp(step<0?(w>h?520:390):314));
   // Let a long group name wrap before squeezing out the count or exit.
   int limit=Math.max(dp(72),width-card.getPaddingLeft()-card.getPaddingRight()
     -(int)Math.ceil(counter.getPaint().measureText(counter.getText().toString()))-dp(54)
     -(int)Math.ceil(counter.getPaint().measureText("退出")));
   if(chapter.getMaxWidth()!=limit)chapter.setMaxWidth(limit);
   card.measure(MeasureSpec.makeMeasureSpec(width,MeasureSpec.EXACTLY),
                MeasureSpec.makeMeasureSpec(area.height,MeasureSpec.AT_MOST));
   int height=card.getMeasuredHeight();
   Rect at=anchor(area,width,height);
   card.layout(at.left,at.top,at.right,at.bottom);
   arrow.rewind();
   bubble.rewind();
   bubble.addRoundRect(at.left,at.top,at.right,at.bottom,dp(21),dp(21),Path.Direction.CW);
   if(area.highlight){
    pointer(at,dp(10));
    bubble.op(arrow,Path.Op.UNION);
   }
   mask.rewind();outline.rewind();
   mask.setFillType(Path.FillType.EVEN_ODD);
   mask.addRect(0,0,w,h,Path.Direction.CW);
   if(!hole.isEmpty()){
    float radius=Math.min(dp(hole.width()<=dp(55)?28:14),Math.min(hole.width(),hole.height())/2);
    if(sheet.getVisibility()==VISIBLE)radius=dp(16);
    inset.set(hole);inset.inset(dp(1),dp(1));
    outline.addRoundRect(inset,radius-dp(1),radius-dp(1),Path.Direction.CW);
    mask.addPath(outline);
   }
   invalidate();
  }
  // The mask and card are drawn after the current page and its real controls.
  @Override protected boolean drawChild(Canvas c,View child,long time){
   if(child==card)drawSpotlight(c);
   return super.drawChild(c,child,time);
  }
  void drawSpotlight(Canvas c){
   paint.setStyle(Paint.Style.FILL);
   paint.setColor(frost?0xb3232326:aurora?0xb30e1030:0xb309201c);
   c.drawPath(mask,paint);
   if(!hole.isEmpty()){
    paint.setStyle(Paint.Style.STROKE);paint.setStrokeWidth(dp(2));
    paint.setColor(frost?0xfff8f7f5:aurora?0xffb9baff:0xff9deacb);c.drawPath(outline,paint);
   }
   // A single opaque outline keeps the pointer visible over photos and masks the text underneath.
   paint.setStyle(Paint.Style.FILL);
   paint.setColor(frost?(night?0xff39393f:0xfffaf9f8):(surface|0xff000000));
   c.drawPath(bubble,paint);
   paint.setStyle(Paint.Style.STROKE);paint.setStrokeWidth(Math.max(1,dp(1)));
   paint.setColor(night?0x68ffffff:0x40232a3e);c.drawPath(bubble,paint);
  }
 }

 TextView spaceStatus;
 Space spaceTask;
 AlertDialog spacePopup;
 String[] permissions(){return Build.VERSION.SDK_INT>=33?new String[]{"android.permission.READ_MEDIA_IMAGES","android.permission.READ_MEDIA_VIDEO","android.permission.ACCESS_MEDIA_LOCATION"}:Build.VERSION.SDK_INT>=29?new String[]{"android.permission.READ_EXTERNAL_STORAGE","android.permission.ACCESS_MEDIA_LOCATION"}:new String[]{"android.permission.READ_EXTERNAL_STORAGE"};}
 boolean allowed(){for(String p:permissions())if(checkSelfPermission(p)!=0)return false;return true;}
 void spaceDialog(){
  if(busy){toast("请等当前操作完成");return;}
  AlertDialog d=spaceForm();
  spacePopup=d;d.setOnDismissListener(z->{if(spaceTask!=null)spaceTask.stopped=true;clearReview();spacePopup=null;});
  d.show();d.getButton(-1).setOnClickListener(e->{
   if(vault.token().isEmpty()){spaceStatus.setText("请先连接并配对电脑");return;}
   if(!allowed())requestPermissions(permissions(),82);else beginSpace();
  });
 }
 AlertDialog spaceForm(){
  LinearLayout content=row(true);pad(content,18,4);
  Prompt.line(this,content,"核对电脑备份",green,true);
  Prompt.line(this,content,"先比对原件并检查预览，再按日期和类型选择。证件初筛可能遗漏，请核对后再删除。",muted,false);
  LinearLayout result=Prompt.group(this,content);
  spaceStatus=Prompt.line(this,result,vault.pref.getString("report14","检查不会删除文件。"),fg,false);
  reviewButton=button("选择清理范围",true,()->{
   if(verified==null||busy)return;
   cleanup=new Cleanup(this,verified);cleanup.show();
  });
  reviewButton.setVisibility(View.GONE);add(content,reviewButton,-1,-2,0,6);
  reportDetails=button("查看检查详情",false,()->{if(verified!=null)new Prompt(this).setTitle("本次核对").setMessage(verified.details).setPositiveButton("返回",null).show();});
  reportDetails.setVisibility(View.GONE);add(content,reportDetails,-1,-2,0,6);
  ScrollView sc=new ScrollView(this);sc.addView(content);
  return new Prompt(this).setTitle("释放空间").setView(sc).setNegativeButton("关闭",null).setPositiveButton("开始检查",null).create();
 }
 @Override public void onRequestPermissionsResult(int code,String[] p,int[] result){
  super.onRequestPermissionsResult(code,p,result);
  if(code==83){if(allowed())new Wireless(this).schedule(false);else toast("未获得照片权限，本次未上传");return;}
  if(code==82&&spacePopup!=null){
   if(allowed())beginSpace();else spaceStatus.setText("需要读取照片、视频及原始媒体元数据才能核对。未执行检查。");
  }
 }
 void beginSpace(){
  if(busy||spacePopup==null)return;
  busy=true;
  clearReview();AlertDialog d=spacePopup;d.getButton(-1).setEnabled(false);d.getButton(-2).setText("停止检查");
  d.getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
  spaceStatus.setText("正在准备检查…");
  Space task=new Space(this);spaceTask=task;
  jobs.execute(()->{
   String report;
   try{report=task.run();if(!task.stopped)vault.pref.edit().putString("report14",report).apply();}
   catch(Exception e){report="未完成检查，请确认电脑已开启只读连接。\n"+reason(e);}
   final String msg=report;
   ui(()->{
    busy=false;spaceTask=null;
    if(!foreground)vault.tunnel.stop();
    if(spacePopup==d){
     d.getWindow().clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
     d.getButton(-1).setEnabled(true);d.getButton(-1).setText("重新检查");d.getButton(-2).setText("关闭");
     if(!task.stopped&&task.finished>0&&!task.candidates.isEmpty()&&Build.VERSION.SDK_INT>=30){
      verified=task;reviewButton.setVisibility(View.VISIBLE);reportDetails.setVisibility(View.VISIBLE);adapter.notifyDataSetChanged();
     }
     spaceStatus.setText(task.stopped?"已停止检查，未删除任何文件。":msg);
    }
   });
  });
 }

 Cleanup cleanup;
 TextView reviewButton,reportDetails;
 Space verified;
 AlertDialog warning;
 void clearReview(){
  if(cleanup!=null){cleanup.dismiss();cleanup=null;}
  if(reportDetails!=null)reportDetails.setVisibility(View.GONE);
  if(verified!=null)verified.stopped=true;
  verified=null;
  if(reviewButton!=null)reviewButton.setVisibility(View.GONE);
  if(warning!=null){warning.dismiss();warning=null;}
 }
 void review(){
  Space t=verified;
  if(t==null||t.eligible.isEmpty()||busy)return;
  try{if(!t.current()){clearReview();toast("核对已过期或媒体库有变化，请重新检查");return;}}
  catch(Exception e){clearReview();toast("无法确认手机媒体库，请重新检查");return;}
  int n=t.eligible.size();
  LinearLayout body=row(true);pad(body,18,6);
  Prompt.line(this,body,"本批共 "+n+" 项，约 "+Space.gb(t.batchSize)+"。",fg,true);
  Prompt.line(this,body,"照片 "+(n-t.clipCount)+" 张，视频 "+t.clipCount+" 个。每批最多 2,000 项。",muted,false);
  LinearLayout risk=Prompt.group(this,body);
  Prompt.line(this,risk,"永久删除无法从手机回收站恢复，云同步也可能传播删除操作。",warningColor,true);
  Prompt.line(this,risk,"建议先将原件另存一份并校验。",fg,false);
  Prompt.line(this,body,"只处理本轮核对通过的手机原件。离线预览和电脑原件会保留。",fg,false);
  Prompt.line(this,body,"继续后会再次核对状态，再由安卓系统确认。",muted,false);
  warning=new Prompt(this,true).setTitle("永久删除手机原件？").setView(body)
    .setNegativeButton("取消",null).setPositiveButton("继续到系统确认",(dialog,which)->submit(t)).show();
 }
 void submit(Space t){
  if(verified!=t||busy||spacePopup==null||!foreground)return;
  if(cleanup!=null){cleanup.dismiss();cleanup=null;}
  AlertDialog d=spacePopup;busy=true;reviewButton.setEnabled(false);d.getButton(-1).setEnabled(false);
  spaceStatus.setText("正在复核两端状态…");
  jobs.execute(()->{
   String failure="";
   try{t.validate();}catch(Exception ex){failure=reason(ex);}
   final String error=failure;
   ui(()->{
    busy=false;
    if(!foreground)vault.tunnel.stop();
    if(spacePopup!=d)return;
    d.getButton(-1).setEnabled(true);reviewButton.setEnabled(true);
    try{
     if(!error.isEmpty())throw new IOException(error);
     if(!foreground||verified!=t||!t.current()||Build.VERSION.SDK_INT<30)throw new IOException("检查已失效");
     PendingIntent request=android.provider.MediaStore.createDeleteRequest(getContentResolver(),new ArrayList<>(t.eligible));
     startIntentSenderForResult(request.getIntentSender(),83,null,0,0,0);
     vault.pref.edit().remove("report14").apply();
     d.dismiss();
    }catch(Exception ex){
     clearReview();spaceStatus.setText("没有提交删除请求。请重新检查。\n"+reason(ex));
    }
   });
  });
 }
}
