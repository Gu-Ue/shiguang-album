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
 boolean aurora;
 Aurora light;
 Bitmap ribbon;
 // Use the same colorAccent in framework controls, dialogs and our custom views.
 int albumTheme(){
  int id=aurora?getResources().getIdentifier("AlbumAurora","style",getPackageName()):0;
  return id==0?getApplicationInfo().theme:id;
 }
 void palette(){
  aurora=getSharedPreferences(LOOK,MODE_PRIVATE).getBoolean("aurora",true);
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
  if(aurora){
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
  int tab,row,top,section,step=-1,slot,detail; int[] rows,tops;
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
  if(guide!=null)v.step=guide.step;
  if(sectionDialog!=null&&sectionDialog.isShowing())v.section=sectionKind;
  if(sequence!=null&&viewer!=null&&viewer.isShowing())v.open=sequence.get(at).tag;
  v.selecting=selection.active;
  if(v.selecting)for(Vault.Item item:shown)if(selection.has(item.tag))v.selected.add(item.tag);
  return v;
 }
 void resumeBrowse(BrowseState v){
  if(v==null){filter();return;}
  System.arraycopy(v.rows,0,deck.rows,0,Math.min(v.rows.length,deck.rows.length));System.arraycopy(v.tops,0,deck.tops,0,Math.min(v.tops.length,deck.tops.length));
  deck.timelineAnchor=v.timeline;
  album=v.folder;dayFilter=v.day;tab=v.tab;resultTitle=v.title;results.putAll(v.result);
  setQuery(v.query);deck.restore(v.slot,v.detail);
  if(v.find){find.setVisibility(View.VISIBLE);findButton.setText("收起");}
  if(v.selecting&&!shown.isEmpty()){
   startSelection(-1);for(String key:v.selected)selection.toggle(key);refreshSelection();
  }
  grid.setSelectionFromTop(v.row,v.top);
  restoreAnchor(v.anchor,false);
  if(v.open!=null)for(int i=0;i<shown.size();i++)if(v.open.equals(shown.get(i).tag)){show(i);break;}
  if(v.section==3)connectDialog();
  if(v.step>=0)root.post(()->{tour();guide.page(v.step);});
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
      ((TextView)line.getChildAt(1)).setText(label.isEmpty()?"":"  ·  "+label);
     }
    }
   }
   if(!q.isEmpty())filter();
  });
 }
 MonthRail months;
 volatile JSONObject docs=new JSONObject();
 void updateDocs(boolean live)throws Exception{
  File f=new File(getFilesDir(),"docs.json");
  byte[] data=live?vault.get("documents",2000000):Vault.read(new FileInputStream(f),2000000);
  JSONObject j=new JSONObject(new String(data,"UTF-8"));
  if(live)vault.save(f,data);docs=j;
 }
 boolean suspect(Vault.Item x){return docs.optInt(x.tag,0)==1&&!vault.pref.getBoolean("ordinary."+x.tag,false);}
 boolean kept(Vault.Item x){return vault.pref.getBoolean("keep."+x.tag,false)||suspect(x);}
 static final int HEART=4,FAVORITES=7,SHOTS=8,STILLS=9,ON_DAY=10;
 String dayFilter="";
 boolean favoritesChanged;
 ImageButton heartButton,markSelected;
 boolean favorite(Vault.Item x){return vault.pref.getBoolean("heart."+x.tag,false);}
 boolean protectedFavorite(String tag){return vault.pref.getBoolean("heart."+tag,false);}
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
 void toggleFavorite(){
  if(sequence==null||stage==null||!stage.idle())return;
  Vault.Item item=sequence.get(at);
  boolean save=!favorite(item);
  SharedPreferences.Editor edit=vault.pref.edit();
  if(save)edit.putBoolean("heart."+item.tag,true);else edit.remove("heart."+item.tag);
  edit.apply();
  favoritesChanged=true;markHeart(heartButton,save);adapter.updateVisible();
  heartButton.animate().cancel();heartButton.setScaleX(.74f);heartButton.setScaleY(.74f);
  heartButton.animate().scaleX(1).scaleY(1).setDuration(200)
   .setInterpolator(new android.view.animation.OvershootInterpolator(1.5f)).start();
  heartButton.performHapticFeedback(HapticFeedbackConstants.VIRTUAL_KEY);
  heartButton.announceForAccessibility(save?"已收藏":"已取消收藏");
 }
 void collections(){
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
  LinearLayout box=row(true);box.setBackground(fill(surface,26));pad(box,16,14);
  LinearLayout title=row(false);pad(title,6,3);
  add(title,text("浏览照片",22,fg,true),0,-2,1,0);
  title.addView(button("完成",false,close));box.addView(title);
  int[] kinds={0,FAVORITES,STILLS,2,SHOTS};
  int[] counts={total,stars,total-videos,videos,shots};
  String[] names={"全部项目","个人收藏","仅照片","视频","截屏"};
  for(int i=0;i<kinds.length;i++){
   final int target=kinds[i];
   LinearLayout cell=row(false);pad(cell,12,13);cell.setMinimumHeight(dp(48));
   if(tab==target)cell.setBackground(fill(pale,16));
   TextView label=text(names[i],16,target==FAVORITES?(night?0xffffa8b5:0xffad3153):fg,tab==target);
   add(cell,label,0,-2,1,0);
   cell.addView(text(counts[i]+(tab==target?"    ✓":"  ›"),15,tab==target?green:muted,false));
   cell.setOnClickListener(v->{close.run();go(target);});add(box,cell,-1,-2,0,2);
  }
  View divider=new View(this);divider.setBackgroundColor(line);add(box,divider,-1,1,0,6);
  Switch hide=new Switch(this);hide.setText("主图库隐藏截屏");hide.setTextColor(fg);
  hide.setTextSize(15);pad(hide,10,12);hide.setMinHeight(dp(48));
  hide.setChecked(vault.pref.getBoolean("hideShots",false));box.addView(hide);
  hide.setOnCheckedChangeListener((b,enabled)->{
   vault.pref.edit().putBoolean("hideShots",enabled).apply();
   if(tab==0)filter();
  });
  TextView note=text("按文件名和目录识别，仍可在「截屏」中查看。",13,muted,false);
  pad(note,10,4);box.addView(note);
  ScrollView scroller=new ScrollView(this);scroller.addView(box);
  outside.setBackgroundColor((aurora?0x57091026:0x570c1415));
  outside.setOnClickListener(v->close.run());box.setClickable(true);
  FrameLayout.LayoutParams params=new FrameLayout.LayoutParams(
   Math.min(dp(500),Math.max(dp(210),getResources().getDisplayMetrics().widthPixels-dp(20))),-2,Gravity.BOTTOM|Gravity.CENTER_HORIZONTAL);
  params.setMargins(0,dp(12),0,dp(12));outside.addView(scroller,params);
  d.setContentView(outside);d.show();
  Window w=d.getWindow();
  if(w!=null){w.setBackgroundDrawable(new ColorDrawable(Color.TRANSPARENT));w.setLayout(-1,-1);}
  outside.open(scroller,scroller,close,dp(42));
 }

 Motion.Sheet infoShade;
 LinearLayout infoCard;
 void endInfo(){
  if(infoShade==null)return;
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
  TextView arrow=text("›",20,green,false);arrow.setPadding(dp(9),0,0,0);r.addView(arrow);
  r.setOnClickListener(a->act.run());r.setContentDescription(label+"，"+value);
  add(parent,r,-1,-2,0,4);
 }
 void showInfo(){
  if(viewerBody==null||sequence==null||infoShade!=null||photo!=null&&photo.closing)return;
  final Vault.Item x=sequence.get(at);
  Motion.Sheet shade=new Motion.Sheet(this);infoShade=shade;
  shade.setBackgroundColor((aurora?0x59050820:0x59060e10));shade.setOnClickListener(v->hideInfo());
  LinearLayout card=infoCard=row(true);card.setClickable(true);card.setBackground(fill(surface,26));
  card.setGravity(Gravity.CENTER_HORIZONTAL);
  View handle=new View(this);handle.setBackground(fill(line,5));
  add(card,handle,dp(42),dp(5),0,9);
  LinearLayout top=row(false);pad(top,18,0);
  TextView name=text(x.name,18,fg,true);name.setSingleLine();name.setEllipsize(TextUtils.TruncateAt.MIDDLE);
  add(top,name,0,-2,1,0);
  TextView done=button("完成",false,this::hideInfo);done.setBackgroundColor(Color.TRANSPARENT);pad(done,8,4);done.setMinimumHeight(dp(48));top.addView(done);
  card.addView(top);
  ScrollView scroll=new ScrollView(this);LinearLayout body=row(true);pad(body,14,10);
  int width=Math.min(dp(520),Math.max(dp(210),viewerBody.getWidth()-dp(20)));
  if(name.getPaint().measureText(x.name)+done.getPaint().measureText("完成")+dp(56)>width){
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
   TextView tip=text("双指转动可旋转照片，仅影响当前查看。",13,muted,false);
   pad(tip,5,6);body.addView(tip);
  }
  infoLink(body,"查看当天",x.date+(x.dateSource.isEmpty()?"":" · "+x.dateSource),()->locate(x,true));
  infoLink(body,"所在相册",x.album,()->locate(x,false));
  if(!x.video){
   TextView share=button("去定位分享至微信或其他应用",false,()->ShareFile.share(this,x));
   add(body,share,-1,-2,0,4);
   TextView match=button("查找相似照片",true,()->{endInfo();findSimilar(x);});
   match.setMinimumHeight(dp(48));add(body,match,-1,-2,0,4);
  }
  scroll.addView(body);add(card,scroll,-1,-2,1,0);
  FrameLayout.LayoutParams lp=new FrameLayout.LayoutParams(width,-2,Gravity.BOTTOM|Gravity.CENTER_HORIZONTAL);
  lp.setMargins(0,dp(12),0,dp(12));shade.addView(card,lp);
  viewerBody.addView(shade,new FrameLayout.LayoutParams(-1,-1));
  shade.open(card,scroll,this::hideInfo,dp(94));
  done.requestFocus();
 }

 final KeepSelection selection=new KeepSelection();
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
 void hideSearch(){
  find.setVisibility(View.GONE);findButton.setText("搜索");search.clearFocus();
  getSystemService(android.view.inputmethod.InputMethodManager.class).hideSoftInputFromWindow(root.getWindowToken(),0);
 }
 void searchPanel(){
  if(find.getVisibility()==View.VISIBLE){search.setText("");hideSearch();return;}
  find.setVisibility(View.VISIBLE);findButton.setText("收起");search.requestFocus();
  search.post(()->getSystemService(android.view.inputmethod.InputMethodManager.class).showSoftInput(search,0));
 }
 boolean settingQuery;
 final Map<String,TextView> timeChips=new LinkedHashMap<>();
 void setQuery(String value){
  settingQuery=true;
  try{search.setText(value);}finally{settingQuery=false;}
  filter();
 }
 boolean shortWide(){
  Configuration c=getResources().getConfiguration();
  return c.screenHeightDp<460&&c.screenWidthDp>=610;
 }
 void alignSearch(){
  boolean side=shortWide();
  find.setOrientation(side?LinearLayout.HORIZONTAL:LinearLayout.VERTICAL);
  for(int i=0;i<find.getChildCount();i++){
   View child=find.getChildAt(i);
   child.setLayoutParams(side?new LinearLayout.LayoutParams(0,-2,i==0?1.15f:1):new LinearLayout.LayoutParams(-1,-2));
  }
  heading.setTextSize(side?22:26);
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
  Prompt.divider(this,choices);
  Switch kept=pageSwitch(choices,3,preview.getChildAt(3));
  Prompt.divider(this,choices);
  Switch ai=pageSwitch(choices,HomeSwipe.AI,preview.getChildAt(HomeSwipe.position(HomeSwipe.ALL,HomeSwipe.AI)));
  Prompt.line(this,body,"隐藏页面会收起相关入口，保留人物分组、原件保护和对话记录。",muted,false);
  PromptCard dialog=new PromptCard(this,"页面显示",body,"恢复默认",()->{
   people.setChecked(true);kept.setChecked(true);ai.setChecked(true);
  },"取消","保存",null);
  dialog.positive.setOnClickListener(v->{
   int pages=HomeSwipe.FIXED|(ai.isChecked()?1<<HomeSwipe.AI:0)|(people.isChecked()?1<<2:0)|(kept.isChecked()?1<<3:0);
   dialog.dismiss();savePages(pages);
  });
  dialog.show();
 }
 // Rounded touch feedback stays in the navigation control. Nothing runs on the photo grid.
 RippleDrawable touchSurface(int base,int radius){
  return new RippleDrawable(android.content.res.ColorStateList.valueOf((green&0xffffff)|0x24000000),
    fill(base,radius),fill(white,radius));
 }
 void nav(){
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
            null,fill(white,22)));
    add(dest,new NavIcon(this,i,false),dp(23),dp(23),0,1);
    TextView label=text(labels[i],13,muted,false);label.setGravity(Gravity.CENTER);
    label.setMaxLines(1);label.setEllipsize(TextUtils.TruncateAt.END);
    if(side)label.setPadding(dp(6),0,0,0);
    add(dest,label,side?-2:-1,-2,0,0);dest.setContentDescription(labels[i]);
    dest.setOnClickListener(z->deck.open(slot));
    add(filters,dest,0,side?dp(46):lineHeight(54,13,32),1,2);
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
  heading.setText(tab==1?"我的相册":tab==2?"视频":tab==3?"人物":tab==4?"画面搜索":tab==5?"疑似证件":tab==6?"手机保留":tab==FAVORITES?"个人收藏":tab==SHOTS?"截屏":tab==STILLS?"仅照片":tab==ON_DAY?"当天照片":"时光相册");
  assistantPick.setVisibility(visiblePage(HomeSwipe.AI)?View.VISIBLE:View.GONE);
  boolean scopedAssistant=visiblePage(HomeSwipe.AI)&&(tab==1||tab==4&&resultTitle.startsWith("相册 · "));
  extra.setVisibility(scopedAssistant||tab==0||tab==2||tab>=5?View.VISIBLE:View.GONE);
  extra.setText(tab==6?"疑似证件":tab==5?"全部保留":tab==0&&vault.pref.getBoolean("hideShots",false)?"已筛选 ▾":"筛选 ▾");
  if(scopedAssistant)extra.setText("AI 选片");
  extra.setOnClickListener(v->{if(scopedAssistant)AlbumAssistant.open(this,"album");else if(tab==5||tab==6)go(tab==6?5:6);else collections();});
 }
 void toolRow(LinearLayout box,String title,Runnable fn){
  LinearLayout r=row(false);pad(r,16,11);r.setMinimumHeight(dp(54));
  add(r,text(title,16,fg,false),0,-2,1,0);r.addView(text("›",21,green,false));
  r.setBackground(touchSurface(Color.TRANSPARENT,16));
  r.setOnClickListener(v->fn.run());box.addView(r);
 }
 LinearLayout section(LinearLayout container,String label){
  TextView title=text(label,15,muted,true);title.setPadding(dp(2),dp(19),0,dp(8));container.addView(title);
  LinearLayout card=row(true);card.setBackground(fill(surface,18));container.addView(card);return card;
 }
 void appearancePicker(LinearLayout body){
  LinearLayout box=section(body,"外观");
  LinearLayout styles=row(false);pad(styles,4,4);box.addView(styles);
  for(int i=0;i<2;i++){
   final boolean effect=i==0,selected=effect==aurora;
   TextView v=button(effect?"✦  极光":"经典",false,()->{
    if(aurora==effect)return;
    if(busy){toast("请等当前操作完成后再切换外观");return;}
    getSharedPreferences(LOOK,MODE_PRIVATE).edit().putBoolean("aurora",effect).apply();
    switchSkin(appearance);
   });
   v.setSelected(selected);v.setTextColor(selected?(aurora?white:accentInk):fg);v.setMinimumHeight(dp(44));
   v.setBackground(selected?(aurora?Aurora.button(dp(16)):touchSurface(green,16)):touchSurface(surface,16));
   add(styles,v,0,-2,1,2);
  }
  RadioGroup group=new RadioGroup(this);group.setBaselineAligned(false);
  Configuration cfg=getResources().getConfiguration();
  boolean stack=cfg.screenWidthDp-50<3*(56*cfg.fontScale+12);
  group.setOrientation(stack?LinearLayout.VERTICAL:LinearLayout.HORIZONTAL);
  pad(group,4,4);box.addView(group);
  for(Appearance mode:Appearance.values()){
   boolean active=mode==appearance;
   RadioButton b=new RadioButton(this,null,0);b.setClickable(true);b.setFocusable(true);
   b.setId(View.generateViewId());b.setText(mode.label);b.setTextSize(14);
   b.setButtonDrawable((Drawable)null);b.setGravity(Gravity.CENTER);
   b.setMinWidth(0);b.setMinimumWidth(0);b.setMinimumHeight(dp(48));pad(b,4,8);
   b.setTextColor(active?accentInk:fg);b.setBackground(fill(active?green:surface,14));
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
   @Override protected void onMeasure(int w,int h){if(getPaddingBottom()!=dockInset)setPadding(0,0,0,dockInset);super.onMeasure(w,h);}
  };
  scroll.setClipToPadding(false);scroll.setForeground(new Mist(0));scroll.setVerticalScrollBarEnabled(false);scroll.setBackgroundColor(bg);
  LinearLayout body=row(true);pad(body,16,0);scroll.addView(body);
  homeTitle(body,"相册管理");
  TextView stat=text(vault.list.size()+" 项预览  ·  "+(online?"电脑已连接":"离线浏览"),16,green,false);pad(stat,2,2);body.addView(stat);
  TextView linkCard=button(online?"电脑已连接    ·    更新预览  ›":"连接电脑  ›",true,this::connectDialog);
  linkCard.setMinimumHeight(dp(54));
  LinearLayout.LayoutParams linkParams=new LinearLayout.LayoutParams(-1,-2);linkParams.topMargin=dp(14);
  body.addView(linkCard,linkParams);
  TextView wifi=button("Wi-Fi 增量备份  ›",false,()->new Wireless(this).dialog());
  wifi.setMinimumHeight(dp(48));add(body,wifi,-1,-2,0,4);
  LinearLayout navigation=section(body,"导航");
  toolRow(navigation,"页面显示",this::pageSettings);
  AlbumAssistant job=deck.assistant;
  if(!visiblePage(HomeSwipe.AI)&&job!=null&&(job.busy||job.waiting)){
   toolRow(navigation,"停止 AI 任务",()->{
    if(deck.assistant==job&&(job.busy||job.waiting)){
     job.cancel();toast("已停止，已发出的请求可能仍会计费");
    }
   });
   navigation.getChildAt(navigation.getChildCount()-1).setTag("stopHiddenAI");
  }
  appearancePicker(body);
  LinearLayout safe=section(body,"手机空间");
  if(visiblePage(3)){
   toolRow(safe,"手机保留",()->deck.open(3));toolRow(safe,"疑似证件",()->{deck.open(3);go(5);});
  }
  toolRow(safe,"释放空间",this::spaceDialog);
  LinearLayout link=section(body,"离线浏览");
  toolRow(link,"导入离线包",this::pick);
  LinearLayout help=section(body,"使用帮助");
  toolRow(help,"使用教程",()->{deck.open(home());root.post(this::tour);});
  return scroll;
 }
 void startSelection(int first){
  if(busy||shown.isEmpty()){toast(busy?"正在同步，请稍候":"当前没有可选择的照片");return;}
  selection.begin();if(first>=0&&first<shown.size())selection.toggle(shown.get(first).tag);
  hideSearch();head.setVisibility(View.GONE);strip.setVisibility(View.GONE);filters.setVisibility(View.GONE);
  selectionTop.setVisibility(View.VISIBLE);selectionBottom.setVisibility(View.VISIBLE);refreshSelection();
 }
 void stopSelection(){
  if(!selection.active)return;((PinchGrid)grid).endDrag(false);selection.end();
  selectionTop.setVisibility(View.GONE);selectionBottom.setVisibility(View.GONE);
  head.setVisibility(View.VISIBLE);strip.setVisibility(View.VISIBLE);filters.setVisibility(deck.detail<0&&Integer.bitCount(homePages)>1?View.VISIBLE:View.GONE);
  if(!q.isEmpty()){find.setVisibility(View.VISIBLE);findButton.setText("收起");updateTimes();}
  adapter.updateVisible();
 }
 void toggleItem(int i){
  if(i<0||i>=shown.size())return;
  if(selection.active){selection.toggle(shown.get(i).tag);refreshSelection();}
  else show(i);
 }
 void refreshSelection(){
  int marked=0,stars=0,n=selection.count();
  for(String tag:selection.tags()){
   if(vault.pref.getBoolean("keep."+tag,false)||(docs.optInt(tag,0)==1&&!vault.pref.getBoolean("ordinary."+tag,false)))marked++;
   if(protectedFavorite(tag))stars++;
  }
  markHeart(markSelected,n>0&&stars==n);markSelected.setEnabled(n>0);
  markSelected.setAlpha(n==0?.4f:1f);
  selectionCount.setText("已选 "+n+" 项");allButton.setText(n==shown.size()?"清空":"全选");
  addKeep.setEnabled(n>marked);removeKeep.setEnabled(marked>0);
  addKeep.setAlpha(n>marked?1f:.38f);removeKeep.setAlpha(marked>0?1f:.38f);
  adapter.updateVisible(true);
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
  if(!add&&docsCount>0)note="包含 "+docsCount+" 项疑似证件，取消后将不再自动保护这些项目。\n\n"+note;
  new Prompt(this,!add).setTitle((add?"添加到手机保留":"取消手机保留")+" · "+tags.size()+" 项")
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
  field.setHint(hint);field.setTextSize(16);field.setSingleLine(true);
  field.setIncludeFontPadding(false);field.setTextColor(fg);field.setHintTextColor(muted);
  field.setGravity(Gravity.CENTER_VERTICAL|Gravity.START);
  field.setBackground(fill(night?placeholder:(aurora?0xffeaedff:0xffeaf0ee),16));pad(field,14,6);
  field.setMinimumHeight(lineHeight(48,16,10));
 }
 void homeTitle(LinearLayout body,String label){
  LinearLayout bar=row(false);bar.setGravity(Gravity.CENTER_VERTICAL);
  bar.setPadding(dp(16),dp(8),dp(16),0);
  if(aurora)bar.setBackground(new Aurora(this,night,light.field));
  TextView title=text(label,shortWide()?22:26,fg,true);title.setSingleLine();
  add(bar,title,0,lineHeight(46,15,12),1,0);
  LinearLayout.LayoutParams params=new LinearLayout.LayoutParams(-1,-2);
  params.setMargins(-dp(16),0,-dp(16),dp(8));
  body.setClipToPadding(false);body.addView(bar,params);
 }
 void subHeader(LinearLayout body,Dialog dialog,String title){
  LinearLayout bar=row(false);
  if(aurora&&light!=null){bar.setBackground(new Aurora(this,night,light.field));pad(bar,0,4);}
  TextView back=button("‹ 返回",false,dialog::dismiss);pad(back,12,7);back.setMinimumHeight(dp(46));back.setBackground(fill(pale,23));
  bar.addView(back);
  TextView name=text(title,22,fg,true);name.setMaxLines(1);name.setEllipsize(TextUtils.TruncateAt.END);
  add(bar,name,0,-2,1,12);body.addView(bar);
 }
 void directorySearch(LinearLayout parent,EditText edit,String hint){
  edit.setTag("query");styleInput(edit,hint);
  LinearLayout.LayoutParams lp=new LinearLayout.LayoutParams(-1,-2);
  lp.topMargin=dp(6);lp.bottomMargin=-dp(36);
  edit.setTranslationZ(1);edit.setBackground(fill(((night?placeholder:aurora?0xffeaedff:0xffeaf0ee)&0xffffff)|0xdd000000,16));
  parent.addView(edit,lp);
 }
 void pad(View v,int x,int y){v.setPadding(dp(x),dp(y),dp(x),dp(y));}
 TextView text(String s,int size,int color,boolean bold){
  TextView t=new TextView(this,null,0);t.setText(s);t.setTextSize(size);t.setTextColor(color);t.setIncludeFontPadding(false);
  if(bold)t.setTypeface(Typeface.DEFAULT_BOLD);return t;
 }
 GradientDrawable fill(int color,int radius){GradientDrawable d=new GradientDrawable();d.setColor(color);d.setCornerRadius(dp(radius));return d;}
 TextView button(String s,boolean dark,Runnable act){
  TextView v=text(s,15,dark?accentInk:green,true);
  int tint=dark?accentInk:green;
  v.setBackground(new RippleDrawable(android.content.res.ColorStateList.valueOf((tint&0xffffff)|0x21000000),
    fill(dark?green:pale,15),fill(white,15)));
  pad(v,13,11);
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
 public void onCreate(Bundle b){
  applySkin();
  super.onCreate(b);
  BrowseState savedBrowse=(BrowseState)getLastNonConfigurationInstance();
  try{vault=new Vault(this);}catch(Exception e){toast(reason(e));finish();return;}
  homePages=readPages();
  buildHome(savedBrowse==null);
  if(savedBrowse!=null&&savedBrowse.slot==4)deck.restore(4,-1);
  setContentView(root);
  filter();
  jobs.execute(()->{
   try{vault.load();}catch(Exception e){ui(()->toast(reason(e)));}
   try{loadAreas(false);}catch(Exception ignored){}
   try{updateDocs(false);}catch(Exception ignored){}
   try{loadPeople(vault.savedPeople());}catch(Exception ignored){}
   ui(()->{resumeBrowse(savedBrowse);deck.invalidatePage(1);deck.invalidatePage(4);if(!busy&&!vault.token().isEmpty())checkOnline();});
  });
  usbSync(getIntent());
 }
 // Manual appearance controls live on the management page. Replace its themed
 // view tree synchronously, without relaunching, rereading the catalog or
 // briefly selecting Photos. Keep the existing adapter, caches and session.
 void switchSkin(Appearance next){
  handler.removeCallbacks(checkAppearance);
  deck.remember();
  GridAnchor timeline=deck.timelineAnchor;
  int[] rows=deck.rows.clone(),tops=deck.tops.clone();
  CharSequence count=group.getText(),status=progress.getText();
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
 }
 void buildHome(boolean initial){
  root=row(true);root.setBackgroundColor(bg);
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
  head.setPadding(dp(16),dp(8),dp(16),0);
  backHome=button("‹",false,()->deck.open(deck.detail));backHome.setContentDescription("返回上一级");
  pad(backHome,0,0);backHome.setTextSize(26);backHome.setVisibility(View.GONE);add(head,backHome,dp(42),dp(44),0,0);
  heading=text("时光相册",26,fg,true);heading.setSingleLine();heading.setEllipsize(TextUtils.TruncateAt.END);add(head,heading,0,-2,1,0);
  findButton=button("搜索",false,this::searchPanel);findButton.setBackground(touchSurface(aurora?(night?0xea181c38:0xeaffffff):Color.TRANSPARENT,22));pad(findButton,12,6);add(head,findButton,-2,lineHeight(46,15,12),0,2);
  chooseButton=button("选择",false,()->startSelection(-1));chooseButton.setBackground(aurora?Aurora.button(dp(22)):touchSurface(pale,24));if(aurora)chooseButton.setTextColor(white);pad(chooseButton,15,6);add(head,chooseButton,-2,lineHeight(44,15,12),0,0);deck.timeline.addView(head);
  selectionTop=row(false);pad(selectionTop,16,8);selectionTop.setVisibility(View.GONE);
  selectionTop.addView(button("取消",false,this::stopSelection));
  selectionCount=text("",18,fg,true);selectionCount.setGravity(Gravity.CENTER);selectionCount.setSingleLine();selectionCount.setEllipsize(TextUtils.TruncateAt.END);add(selectionTop,selectionCount,0,-2,1,1);
  allButton=button("全选",false,()->{List<String> tags=new ArrayList<>();for(Vault.Item x:shown)tags.add(x.tag);selection.all(tags);refreshSelection();});
  assistantPick=button("AI 选片",false,()->AlbumAssistant.open(this,"selected"));
  pad(assistantPick,5,8);selectionTop.addView(assistantPick);
  selectionTop.addView(allButton);deck.timeline.addView(selectionTop);
  find=row(true);pad(find,13,0);find.setVisibility(View.GONE);
  LinearLayout queryBar=row(false);find.addView(queryBar);
  search=new EditText(this);styleInput(search,"名字、日期、地点");
  search.setImeOptions(android.view.inputmethod.EditorInfo.IME_ACTION_SEARCH);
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
  TextView scene=button("搜画面",true,this::sceneDialog);scene.setTextSize(16);pad(scene,12,5);
  add(queryBar,scene,-2,queryHeight,0,3);
  LinearLayout quick=row(false);
  for(String when:new String[]{"往年今日","近7天","近30天","今天","昨天"}){
   TextView v=button(when,false,()->{
    String next=AlbumQuery.toggleTime(search.getText().toString(),when);
    search.setText(next);search.setSelection(next.length());
    getSystemService(android.view.inputmethod.InputMethodManager.class).hideSoftInputFromWindow(search.getWindowToken(),0);
   });
   v.setTextSize(14);pad(v,10,4);v.setBackground(fill(pale,20));
   timeChips.put(when,v);
   add(quick,v,-2,lineHeight(40,14,10),0,3);
  }
  HorizontalScrollView dates=new HorizontalScrollView(this);
  dates.setHorizontalScrollBarEnabled(false);dates.addView(quick);find.addView(dates);alignSearch();deck.timeline.addView(find);
  fitTiles=vault.pref.getBoolean("fitTiles",false);
  cols=GridScale.restore(vault.pref.getInt("columns",3));
  filters=new Motion.Dock(this);
  GradientDrawable rail=fill((surface&0xffffff)|0xe0000000,30);
  rail.setStroke(Math.max(1,dp(1)),line);filters.setBackground(rail);filters.setClickable(true);
  pad(filters,6,4);
  group=text("",14,muted,false);pad(group,0,6);group.setSingleLine();group.setEllipsize(TextUtils.TruncateAt.MIDDLE);
  group.setOnClickListener(v->{if(tab==3)choosePerson();else if(tab==4){if(resultTitle.startsWith("资料库 · ")||resultTitle.startsWith("相册 · "))chooseAlbum();else sceneDialog();}else if(tab==1)chooseAlbum();});
  strip=row(false);pad(strip,16,0);add(strip,group,0,-2,1,0);
  extra=button("视频",false,()->{});extra.setBackgroundColor(Color.TRANSPARENT);pad(extra,10,6);extra.setMinimumHeight(dp(40));strip.addView(extra);
  colButton=button(cols+" 列",false,this::columnPicker);pad(colButton,10,4);colButton.setMinimumWidth(dp(54));colButton.setBackground(touchSurface(pale,20));
  add(strip,colButton,-2,lineHeight(34,15,8),0,0);
  LinearLayout.LayoutParams stripParams=new LinearLayout.LayoutParams(-1,-2);
  stripParams.bottomMargin=-dp(32);strip.setTranslationZ(1);deck.timeline.addView(strip,stripParams);
  progress=counter("",13,green,true);progress.setTranslationZ(2);pad(progress,16,6);progress.setVisibility(View.GONE);deck.timeline.addView(progress);
  FrameLayout stack=new FrameLayout(this);stack.setMotionEventSplittingEnabled(false);add(deck.timeline,stack,-1,0,1,0);
  if(grid==null)grid=new PinchGrid();
  grid.setClipToPadding(false);grid.setForeground(new Mist(dp(34)));grid.setDivider(null);grid.setDividerHeight(0);grid.setSelector(new ColorDrawable(Color.TRANSPARENT));
  grid.setVerticalScrollBarEnabled(false);grid.setPadding(dp(4),dp(34),dp(GridScale.compact(cols)?20:4),dp(2)+dockInset);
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
  pinned.setClipToPadding(false);pinned.setPadding(dp(4),0,dp(4),dp(14));
  FrameLayout.LayoutParams dateParams=new FrameLayout.LayoutParams(-1,-2,Gravity.TOP);
  dateParams.topMargin=dp(32);stack.addView(pinned,dateParams);
  months=new MonthRail(this,stack);
  FrameLayout.LayoutParams track=(FrameLayout.LayoutParams)months.getLayoutParams();
  track.topMargin=dp(32);
  grid.setOnScrollListener(new AbsListView.OnScrollListener(){public void onScrollStateChanged(AbsListView v,int s){skeletons.scrolling(s!=SCROLL_STATE_IDLE);}public void onScroll(AbsListView v,int first,int visible,int total){months.follow(adapter.photoAt(first));pinDay();if(visible>0)adapter.prefetch(first+visible);}});
  FrameLayout.LayoutParams dock=new FrameLayout.LayoutParams(-1,-2,Gravity.BOTTOM);
  dock.setMargins(dp(12),0,dp(12),dp(8));host.addView(filters,dock);
  selectionBottom=row(false);selectionBottom.setBackgroundColor(surface);pad(selectionBottom,10,9);
  markSelected=icon(HEART,"加入个人收藏",this::selectFavorites);
  markSelected.setBackground(fill(pale,24));add(selectionBottom,markSelected,dp(48),dp(48),0,3);
  TextView addBook=button("加入相册",false,()->new Books(this).add());
  add(selectionBottom,addBook,0,dp(50),1,2);
  removeKeep=button("取消保留",false,()->changeKeep(false));add(selectionBottom,removeKeep,0,dp(50),1,2);
  addKeep=button("添加保留",true,()->changeKeep(true));add(selectionBottom,addKeep,0,dp(50),1,2);
  for(TextView action:new TextView[]{addBook,assistantPick,removeKeep,addKeep}){
   pad(action,2,2);action.setSingleLine();
   action.setAutoSizeTextTypeUniformWithConfiguration(10,15,1,TypedValue.COMPLEX_UNIT_SP);
  }
  pad(removeKeep,3,6);pad(addKeep,3,6);
  selectionBottom.setVisibility(View.GONE);root.addView(selectionBottom);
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
 int cols;
 TextView colButton;
 boolean fitTiles;
 private static final android.view.animation.Interpolator EASE=
   new android.view.animation.PathInterpolator(.22f,.78f,.25f,1);
 boolean motionEnabled(){return android.animation.ValueAnimator.areAnimatorsEnabled();}
 class PinchGrid extends ListView{
  @Override protected void onMeasure(int width,int height){
   if(getPaddingBottom()!=dp(2)+dockInset)setPadding(getPaddingLeft(),dp(34),getPaddingRight(),dp(2)+dockInset);
   super.onMeasure(width,height);
  }
  float startSpan;
  int spread=-1;
  boolean pinching,opened;
  int anchor=-1,last=-1,down=-1;
  float downX,downY,dragX,dragY;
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
   selection.beginRange(shown.get(i).tag);
   refreshSelection();
   getParent().requestDisallowInterceptTouchEvent(true);
  }
  void updateRange(){
   int end=hit(dragX,Math.max(dp(4),Math.min(getHeight()-dp(4),dragY)));
   if(end<0||end==last||anchor<0)return;
   selection.range(anchor,last,end,i->shown.get(i).tag);
   last=end;refreshSelection();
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
   if(selection.active)refreshSelection();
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
    vault.pref.edit().putInt("columns",cols).apply();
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
  @Override protected void dispatchDraw(Canvas canvas){
   int save=canvas.save();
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
      rim.set(parent.getLeft()+tile.getLeft(),parent.getTop()+tile.getTop(),parent.getLeft()+tile.getRight(),parent.getTop()+tile.getBottom());
      rim.inset(dp(2),dp(2));
      int alpha=(int)(255*Math.min(1,(700-elapsed)/360f));
      spot.setStyle(Paint.Style.STROKE);spot.setColor(white);spot.setAlpha(alpha);
      spot.setStrokeWidth(dp(4));canvas.drawRoundRect(rim,dp(4),dp(4),spot);
      spot.setColor(green);spot.setAlpha(alpha);spot.setStrokeWidth(dp(2));canvas.drawRoundRect(rim,dp(4),dp(4),spot);
     }
    }
    postInvalidateOnAnimation();
   }
   canvas.restoreToCount(save);
  }
  PinchGrid(){super(Main.this);}
  public boolean dispatchTouchEvent(MotionEvent event){
   int action=event.getActionMasked();
   if(action==MotionEvent.ACTION_DOWN){
    pinching=opened=blocked=false;spread=-1;resetZoom();
   }
   if(opened)return true;
   if(event.getPointerCount()>=2){pinch(event);return true;}
   if(pinching){finishPinch();return true;}
   if(action==MotionEvent.ACTION_DOWN){
    downX=event.getX();downY=event.getY();down=hit(downX,downY);
   }
   if(action==MotionEvent.ACTION_MOVE){
    float dx=Math.abs(event.getX()-downX),dy=Math.abs(event.getY()-downY);
    if(anchor<0&&selection.active&&down>=0){
     if(dx>dp(9)&&dx>dy*1.3f){cancelChild(event);beginDrag(down);}
     else if(dy>dp(8))down=-1;
    }
    if(anchor>=0){
     if(!moved&&Math.max(dx,dy)>dp(6)){moved=true;cancelChild(event);}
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
 int gap(int count){return dp(GridScale.compact(count)?1:2);}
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
  vault.pref.edit().putInt(key,style).apply();
  if(GridScale.compact(cols)){
   if(style!=Mosaic.GRID)resizeGrid(5,index,y);
   return;
  }
  g.resetZoom();
  adapter.rebuild();adapter.notifyDataSetChanged();
  if(first)g.setSelectionFromTop(0,0);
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
  int previous=cols;cols=count;
  PinchGrid g=(PinchGrid)grid;
  if(!g.pinching||g.blocked)vault.pref.edit().putInt("columns",cols).apply();
  colButton.setText(cols+" 列");
  colButton.setContentDescription(GridScale.title(cols)+"，调整网格");
  grid.setPadding(dp(4),dp(34),dp(GridScale.compact(cols)?20:4),dp(2)+dockInset);
  adapter.rebuild();adapter.notifyDataSetChanged();
  if(!shown.isEmpty()){
   if(y>=0)positionTile(pos,y);
   else grid.setSelectionFromTop(adapter.rowAt(pos),0);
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
   if(active)c.drawText("✓",getWidth()-dp(20)-number.measureText("✓"),center-(number.ascent()+number.descent())/2f,number);
  }
 }

 void columnPicker(){
  if(activeCard!=null)return;
  int key=cols*32+(tab==4?2:0)+(fitTiles?1:0)+(layoutKey()!=null?4:0)+chosenLayout()*8;
  if(gridChoices!=null&&gridChoiceKey==key){gridChoices.show();return;}
  LinearLayout options=row(true);
  LinearLayout title=row(true);pad(title,16,12);
  add(title,text("照片布局",20,fg,true),-1,lineHeight(38,20,4),0,0);
  LinearLayout scales=row(false);title.addView(scales);
  PromptCard dlg=new PromptCard(this,"照片布局",title,options,fitTiles?"填满画框":"显示完整照片",
   ()->{activeCard.dismiss();toggleFit();},"取消",null,null);
  if(layoutKey()!=null){
   int perRow=grid.getWidth()>=dp(480)||shortWide()?4:2;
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
  for(int n:GridScale.STEPS){
   if(options.getChildCount()>0)Prompt.divider(this,options);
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
 int dockInset;
 // Keep the bottom controls outside the page gesture handler. Only the controls intercept taps.
 final class FloatHost extends FrameLayout{
  FloatHost(){super(Main.this);}
  @Override protected void onMeasure(int w,int h){
   dockInset=0;
   if(filters!=null&&filters.getVisibility()==VISIBLE){
    measureChildWithMargins(filters,w,0,h,0);
    dockInset=filters.getMeasuredHeight()+dp(18);
   }
   if(months!=null)((FrameLayout.LayoutParams)months.getLayoutParams()).bottomMargin=dockInset;
   super.onMeasure(w,h);
  }
 }
 // Two narrow, cached gradients. No layer, backdrop blur or frame timer.
 final class Mist extends Drawable{
  final int depth;
  final GradientDrawable top,bottom,date;
  Mist(int size){
   depth=size;
   int clear=bg&0xffffff;
   top=new GradientDrawable(GradientDrawable.Orientation.TOP_BOTTOM,new int[]{bg,clear|0xc4000000,clear});
   date=new GradientDrawable(GradientDrawable.Orientation.TOP_BOTTOM,new int[]{bg,clear|0xda000000,clear|0xc8000000,clear|0xb0000000,clear});
   bottom=new GradientDrawable(GradientDrawable.Orientation.BOTTOM_TOP,new int[]{clear|0xb0000000,clear|0x58000000,clear});
  }
  @Override public void draw(Canvas c){
   Rect b=getBounds();
   if(depth>0){
    if(getCallback()==grid&&pinned!=null&&pinned.getVisibility()==View.VISIBLE){
     date.setBounds(b.left,b.top,b.right,b.top+depth+pinned.getHeight());date.draw(c);
    }else{
     top.setBounds(b.left,b.top,b.right,b.top+depth);top.draw(c);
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
 final class CategoryRail extends HorizontalScrollView{
  final GradientDrawable left=new GradientDrawable(GradientDrawable.Orientation.LEFT_RIGHT,new int[]{bg,bg&0xffffff});
  final GradientDrawable right=new GradientDrawable(GradientDrawable.Orientation.RIGHT_LEFT,new int[]{bg,bg&0xffffff});
  CategoryRail(){super(Main.this);setHorizontalScrollBarEnabled(false);setClipToPadding(false);pad(this,16,0);}
  @Override protected void dispatchDraw(Canvas c){
   super.dispatchDraw(c);
   int x=getScrollX(),end=x+getWidth();
   if(canScrollHorizontally(-1)){left.setBounds(x,0,x+dp(30),getHeight());left.draw(c);}
   if(canScrollHorizontally(1)){right.setBounds(end-dp(30),0,end,getHeight());right.draw(c);}
  }
 }
 // Column count must be final before GridView lays out recycled children.
 final class DirectoryGrid extends GridView{
  final boolean faces;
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
   setForeground(new Mist(dp(46)));
  }
  void attach(LinearLayout body){
   LinearLayout title=(LinearLayout)body.getChildAt(0);
   control=button("列数",false,this::picker);pad(control,12,6);
   control.setBackground(touchSurface(pale,22));control.setMinimumHeight(dp(42));
   title.addView(control);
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
     control.setText(n+" 列");control.setContentDescription((faces?"人物":"相册")+"每行 "+n+" 个，点按选择或双指缩放");
    }
   }
   if(getPaddingBottom()!=dockInset||getPaddingTop()!=dp(46))setPadding(0,dp(46),0,dockInset);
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
 final class Cover extends ImageView{
  final Path outline=new Path();final boolean circle;
  Cover(boolean portrait){super(Main.this);circle=portrait;setBackgroundColor(circle?pale:placeholder);}
  @Override protected void onSizeChanged(int w,int h,int ow,int oh){
   super.onSizeChanged(w,h,ow,oh);outline.rewind();
   float radius=circle?Math.min(w,h)*.5f:dp(aurora?18:14);
   outline.addRoundRect(0,0,w,h,radius,radius,Path.Direction.CW);
  }
  @Override public void draw(Canvas c){
   int save=c.save();c.clipPath(outline);super.draw(c);c.restoreToCount(save);
  }
 }
 void choosePerson(){deck.open(2);}
 View peopleHome(){
  Map<String,Vault.Item> files=new HashMap<>();
  for(Vault.Item x:vault.list)files.put(x.id,x);
  List<Person> matches=new ArrayList<>(people);
  LinearLayout body=row(true);body.setMotionEventSplittingEnabled(false);pad(body,16,0);body.setBackgroundColor(bg);
  homeTitle(body,"人物相册");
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
    Vault.Item file=files.get(p.cover);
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
     ui(()->{if(activeCard!=dlg)return;dlg.dismiss();setResults(4,word+" · "+src,ids);});
    }catch(Exception e){ui(()->{if(activeCard!=dlg)return;label.setTextColor(warningColor);label.setText(reason(e));submit.setEnabled(true);});}
   });
  });
  input.setOnEditorActionListener((v,id,event)->{if(submit.isEnabled())submit.performClick();return true;});
  dlg.show();
 }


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
 View albumHome(){
  Map<String,Integer> counts=new TreeMap<>();
  Map<String,Vault.Item> covers=new HashMap<>();
  for(Vault.Item item:vault.list){
   counts.merge(item.album,1,Integer::sum);
   if(!covers.containsKey(item.album)&&!suspect(item))covers.put(item.album,item);
  }
  List<String> all=new ArrayList<>(counts.keySet());
  Map<String,Integer> repeats=new HashMap<>();
  for(String path:all)repeats.merge(albumLabel(path),1,Integer::sum);
  all.sort(Comparator.comparingInt((String path)->path.endsWith("/DCIM/Camera")?0:path.contains("/MyAlbums/")?1:2)
    .thenComparing(this::albumLabel,java.text.Collator.getInstance(Locale.CHINA)));
  List<String> visible=new ArrayList<>(all);
  LinearLayout body=row(true);body.setMotionEventSplittingEnabled(false);pad(body,16,0);body.setBackgroundColor(bg);
  homeTitle(body,"我的相册");
  if(visiblePage(HomeSwipe.AI))AlbumAssistant.card(this,body);
  Books manager=new Books(this);
  Map<String,List<String>> books=new LinkedHashMap<>();
  for(Map.Entry<String,Set<String>> e:manager.all().entrySet())books.put("相册 · "+e.getKey(),new ArrayList<>(e.getValue()));
  for(Vault.Item x:vault.list)if(!x.category.isEmpty())
    books.computeIfAbsent("资料库 · "+x.category,k->new ArrayList<>()).add(x.id);
  LinearLayout tools=row(false);
  add(tools,button("＋ 新建相册",true,()->{manager.create(Collections.emptyList());}),0,-2,1,3);
  add(tools,button("同步相册",false,()->{manager.request(true);}),0,-2,1,3);
  body.addView(tools);
  TextView status=text(manager.status(),13,muted,false);pad(status,6,4);body.addView(status);
  if(!books.isEmpty()){
   HorizontalScrollView bar=new CategoryRail();
   LinearLayout names=row(false);bar.addView(names);
   for(Map.Entry<String,List<String>> entry:books.entrySet()){
    TextView item=button(entry.getKey()+"  "+entry.getValue().size(),false,()->{setResults(4,entry.getKey(),entry.getValue());});
    item.setSingleLine();item.setMaxWidth(dp(230));item.setEllipsize(TextUtils.TruncateAt.END);add(names,item,-2,-2,0,3);
   }
   LinearLayout.LayoutParams edge=new LinearLayout.LayoutParams(-1,-2);
   edge.setMargins(-dp(16),0,-dp(16),0);body.addView(bar,edge);
  }
  EditText input=new EditText(this);directorySearch(body,input,"搜索相册名或目录");
  DirectoryGrid list=new DirectoryGrid(false);list.attach(body);
  list.setHorizontalSpacing(dp(12));list.setVerticalSpacing(dp(14));
  list.setSelector(new ColorDrawable(Color.TRANSPARENT));
  BaseAdapter items=new BaseAdapter(){
   public int getCount(){return visible.size();}
   public String getItem(int i){return visible.get(i);}
   public long getItemId(int i){return i;}
   public View getView(int i,View old,ViewGroup parent){
    String path=getItem(i),label=albumLabel(path);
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
    boolean picked=tab==1&&path.equals(album);
    cell.setBackground(picked?fill(pale,16):null);
    LinearLayout names=(LinearLayout)cell.getChildAt(1);
    TextView title=(TextView)names.getChildAt(0),hint=(TextView)names.getChildAt(1);
    title.setText(label);title.setTextColor(picked?green:fg);
    boolean duplicate=repeats.get(label)>1;
    hint.setVisibility(duplicate?View.VISIBLE:View.GONE);
    if(duplicate)hint.setText(path.contains("/")?path.substring(0,path.lastIndexOf('/')):"根目录");
    ((TextView)cell.getChildAt(2)).setText(counts.get(path)+" 项");
    ImageView art=(ImageView)cell.getChildAt(0);
    art.getLayoutParams().height=Math.max(dp(54),Math.round(list.getColumnWidth()*.79f));
    Vault.Item cover=covers.get(path);
    if(cover==null||label.matches(".*(证件|卡包|卡证|钱包).*")){
     art.setTag(null);art.setImageDrawable(null);
    }else if(!cover.key().equals(art.getTag())){
     String key=cover.key();art.setTag(key);art.setImageBitmap(fallback(key));
     requestPreview(cover,false,()->deck.pages[1]==body&&key.equals(art.getTag()),art::setImageBitmap);
    }
    return cell;
   }
  };
  list.setAdapter(items);
  list.setOnItemClickListener((v,c,i,id)->{if(i>=0&&i<visible.size()){album=visible.get(i);go(1);}});
  TextView none=text("没有匹配的相册",16,muted,false);none.setGravity(Gravity.CENTER);
  add(body,list,-1,0,1,0);add(body,none,-1,0,1,0);list.setEmptyView(none);
  input.addTextChangedListener(new TextWatcher(){
   public void onTextChanged(CharSequence q,int a,int b,int c){
    String term=q.toString().trim().toLowerCase(Locale.ROOT);visible.clear();
    for(String name:all)if((albumLabel(name)+" "+name).toLowerCase(Locale.ROOT).contains(term))visible.add(name);
    items.notifyDataSetChanged();
   }
   public void beforeTextChanged(CharSequence s,int a,int b,int c){}
   public void afterTextChanged(Editable v){}
  });
  return body;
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
   chip.setSelected(on);chip.setTextColor(on?accentInk:green);chip.setBackground(fill(on?green:pale,20));
  }
 }
 void filter(){
  if(grid==null||selection.active)return;
  boolean hide=vault.pref.getBoolean("hideShots",false);
  boolean entire=tab==0&&!hide&&q.isEmpty();
  List<Vault.Item> all=vault.list;
  List<Vault.Item> next=entire?all:new ArrayList<>();
  AlbumQuery query=q.isEmpty()?null:new AlbumQuery(q,java.time.LocalDate.now());
  if(!entire)for(Vault.Item x:all){
   if((tab==3||tab==4)&&!results.containsKey(x.id)||tab==5&&!suspect(x)||tab==6&&!kept(x))continue;
   if(tab==1&&!album.equals(x.album)||tab==2&&!x.video)continue;
   if(!visibleInCollection(x,hide))continue;
   if(query!=null&&(!query.dateMatches(x.date)||query.memory()&&x.noMemory))continue;
   if(query!=null&&query.hasWords()){
    String index=(x.searchNotes+" "+x.name+" "+x.date+" "+areas.optString(x.tag,"")+" "+x.album.replace("手机/导入/","手机/")+" "+named.getOrDefault(x.id,"")+(x.video?" 视频":" 照片 图片")+(x.album.endsWith("/Camera")?" 相机":"")+(x.album.endsWith("/Screenshots")?" 截图":"")).toLowerCase(Locale.ROOT);
    if(!query.matches(index))continue;
   }
   next.add(x);
  }
  if(tab==4)Collections.sort(next,Comparator.comparingInt(x->results.get(x.id)));
  ((PinchGrid)grid).resetZoom();shown=next;nav();
  updateTimes();if(next.isEmpty())emptyState();
  group.setText(tab==ON_DAY?dayFilter+" · "+next.size()+" 项":tab==3||tab==4?resultTitle+"   ·   "+next.size()+" 项":tab==1?albumLabel(album)+"  ·  "+next.size()+" 项":next.size()+" 项");
  ((PinchGrid)grid).signal=-1;
  adapter.rebuild();months.reset();adapter.notifyDataSetChanged();grid.setSelectionFromTop(0,0);
 }
 FrameLayout pinned;
 int pinnedIndex=-1;
 void pinDay(){
  if(pinned==null)return;
  int first=grid.getFirstVisiblePosition();
  List<GridAdapter.DayRow> rows=adapter.rows;
  int start=0;
  while(start+1<grid.getChildCount()&&grid.getChildAt(start).getBottom()<=dp(32))start++;
  first+=start;
  if(tab==4||first<0||first>=rows.size()||grid.getChildCount()==0||
     rows.get(first).heading&&grid.getChildAt(start).getTop()>=dp(32)){
   pinned.setVisibility(View.GONE);return;
  }
  int header=rows.get(first).header;
  if(header<0||header>=rows.size()||!rows.get(header).heading){pinned.setVisibility(View.GONE);return;}
  if(pinnedIndex!=header){
   pinnedIndex=header;
   LinearLayout v=(LinearLayout)adapter.getView(header,pinned.getChildAt(0),grid);
   v.setPadding(dp(12),dp(6),dp(20),dp(8));
   if(v.getParent()==null)pinned.addView(v,new FrameLayout.LayoutParams(-1,-2));
  }
  pinned.setVisibility(View.VISIBLE);
  int shift=0;
  for(int j=1;start+j<grid.getChildCount()&&first+j<rows.size();j++){
   if(rows.get(first+j).heading){shift=Math.min(0,grid.getChildAt(start+j).getTop()-dp(32)-pinned.getHeight()+dp(14));break;}
  }
  pinned.setTranslationY(shift);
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
   images.execute(()->{
    Bitmap result=vault.thumb(work.item);
    ui(()->{
     loadingCount--;
     if(loading.remove(work.item.key(),work)&&result!=null){
      cache.put(work.item.key(),result);
      for(Target t:work.targets)if(t.active.getAsBoolean())t.show.accept(result);
     }
     pumpPreviews();
    });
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
    if(image!=null&&tile.cold==null&&!fitTiles&&!tile.movie&&!tile.star&&!tile.protectedItem&&!tile.isSelected()){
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
 class MiniTile extends View{
  Motion.Batch.Cold cold;
  Bitmap image;
  boolean star,movie,protectedItem;
  int index;
  volatile int token;
  boolean needsLoad,wasSelecting;
  MiniTile(){
   super(Main.this);
   setOnClickListener(v->{
    if(index>=shown.size()||getTag()!=shown.get(index))return;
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
   index=i;Vault.Item item=shown.get(i);setTag(item);setAlpha(1f);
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
  void mark(){
   Vault.Item item=(Vault.Item)getTag();
   star=favorite(item);movie=item.video;protectedItem=kept(item);
   wasSelecting=selection.active;setSelected(selection.active&&selection.has(item.tag));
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
   Paint pen=tilePaint;
   Rect from=tileSource,to=tileDest;
   int n=getWidth();to.set(0,0,n,getHeight());
   pen.setStyle(Paint.Style.FILL);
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
   if(!isSelected()&&!star&&!movie&&!protectedItem)return;
   float r=Math.min(dp(4),n*.135f);
   pen.setStyle(Paint.Style.FILL);
   if(isSelected()){
    pen.setColor(aurora?0x803c3d9e:0x7704433b);c.drawRect(0,0,n,getHeight(),pen);pen.setColor(white);pen.setStrokeCap(Paint.Cap.ROUND);
    pen.setStrokeWidth(Math.max(2,r*.75f));
    c.drawLine(n*.26f,n*.5f,n*.44f,n*.68f,pen);c.drawLine(n*.44f,n*.68f,n*.76f,n*.32f,pen);
   }else{
    if(star||protectedItem){
     pen.setColor(white);c.drawCircle(n-r*1.65f,r*1.65f,r*1.25f,pen);
     pen.setColor(star?0xffd73c61:(aurora?0xff5345bd:0xff137465));c.drawCircle(n-r*1.65f,r*1.65f,r,pen);
    }
    if(movie){
     pen.setColor((aurora?0xbe0c1030:0xbe0c1718));c.drawCircle(r*2,n-r*2,r*1.65f,pen);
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
    int edge=cellSize(cols),left=k*(availableWidth()+gap(cols))/cols;
    return new Rect(left,0,left+edge,edge);
   }
   target.arrange(style,shown,r.start,r.end-r.start,cols,availableWidth(),gap(cols));
   int x=target.left[k],y=target.top[k];
   return new Rect(x,y,x+target.width[k],y+target.height[k]);
  }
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
  void rebuild(){
   pinnedIndex=-1;if(pinned!=null)pinned.setVisibility(View.GONE);
   int precision=tab==4?0:GridScale.precision(cols);
   int nextStyle=GridScale.compact(cols)?Mosaic.GRID:chosenLayout();
   if(lastItems==shown&&lastPlaces==areas&&lastPrecision==precision&&lastColumns==cols&&style==nextStyle&&!rows.isEmpty())return;
   style=nextStyle;buffered=-1;
   lastColumns=cols;
   for(DayRow row:rows)if(!row.heading&&recycled.size()<4096)recycled.add(row);
   rows.clear();
   if(lastItems!=shown||lastPlaces!=areas||lastPrecision!=precision){
    sections.clear();lastItems=shown;lastPlaces=areas;lastPrecision=precision;
    for(int i=0;i<shown.size();){
     String period=shown.get(i).date.substring(0,precision);
     int end=i;
     LinkedHashSet<String> places=precision==10?new LinkedHashSet<>():null;
     while(end<shown.size()&&shown.get(end).date.startsWith(period)){
      if(places!=null){
       String name=areas.optString(shown.get(end).tag,"");if(!name.isEmpty())places.add(name);
      }
      end++;
     }
     String sub=places==null?(end-i)+" 项":places.isEmpty()?"":places.iterator().next()+(places.size()>1?" 等"+places.size()+"地":"");
     sections.add(new DayRow(i,end,true,period,sub));i=end;
    }
   }
   if(positionByPhoto.length!=shown.size())positionByPhoto=new int[shown.size()];
   for(DayRow header:sections){
    int section=rows.size();header.header=section;
    if(precision>0)rows.add(header);
    for(int a=header.start;a<header.end;){
     int b=a+Mosaic.count(style,cols,header.end-a);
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
  // ListView skips disabled positions on keyboard and accessibility jumps.
  // Keep rows positionable. Individual cells handle the actual taps.
  public View getView(int index,View reuse,ViewGroup parent){
   DayRow r=rows.get(index);
   LinearLayout line=(LinearLayout)reuse;
   if(r.heading){
    if(line==null){
     line=row(false);
     TextView date=text("",17,fg,true);date.setSingleLine(true);line.addView(date);
     TextView area=text("",14,muted,false);area.setSingleLine();area.setEllipsize(TextUtils.TruncateAt.END);
     add(line,area,0,-2,1,0);

    }
    line.setPadding(dp(12),dp(index==0?6:17),dp(8),dp(9));
    TextView date=(TextView)line.getChildAt(0),area=(TextView)line.getChildAt(1);
    date.setTextColor(fg);area.setTextColor(muted);
    date.setText(periodLabel(r.day));date.setTag(r.day);
    area.setText(r.area.isEmpty()?"":"  ·  "+r.area);
    boolean zoom=GridScale.compact(cols);
    line.setOnClickListener(zoom?v->{
     if(!selection.active&&!busy&&r.start<shown.size()){
      int y=Math.max(dp(84),v.getTop()+v.getHeight());
      resizeGrid(cols>=16?10:5,r.start,y);((PinchGrid)grid).hint(r.start);
     }
    }:null);
    line.setClickable(zoom);
    date.setContentDescription(zoom?periodLabel(r.day)+(cols>=16?"，轻点按月显示":"，轻点按日显示"):r.day);
    if(line.getLayoutParams()==null)line.setLayoutParams(new AbsListView.LayoutParams(-1,-2));return line;
   }
   boolean compact=GridScale.compact(cols);
   if(style!=Mosaic.GRID){
    MosaicLine band=line instanceof MosaicLine?(MosaicLine)line:new MosaicLine();
    band.bind(r);return band;
   }
   if(line==null||line instanceof MosaicLine||compact!=(line instanceof MiniStrip))line=compact?new MiniStrip():row(false);
   int width=parent.getWidth()>0?parent.getWidth():getResources().getDisplayMetrics().widthPixels;
   int gap=gap(cols),available=width-grid.getPaddingLeft()-grid.getPaddingRight();
   int size=GridScale.cell(available,gap,cols),spare=available-size*cols-gap*(cols-1);
   if(line.getLayoutParams()==null||line.getLayoutParams().height!=size+gap)
    line.setLayoutParams(new AbsListView.LayoutParams(-1,size+gap));
   int count=r.end-r.start;
   if(line.getChildCount()>count)line.removeViews(count,line.getChildCount()-count);
   for(int k=0;k<count;k++){
    int i=r.start+k;
    int margin=k==0?0:gap+(k*spare/Math.max(1,cols-1)-(k-1)*spare/Math.max(1,cols-1));
    if(compact){
     MiniTile tile=(MiniTile)line.getChildAt(k);
     if(tile==null){
      tile=new MiniTile();
      LinearLayout.LayoutParams lp=new LinearLayout.LayoutParams(size,size);lp.leftMargin=margin;
      line.addView(tile,lp);
     }else{
      LinearLayout.LayoutParams lp=(LinearLayout.LayoutParams)tile.getLayoutParams();
      if(lp.width!=size||lp.height!=size||lp.leftMargin!=margin){
       lp.width=lp.height=size;lp.leftMargin=margin;tile.setLayoutParams(lp);
      }
     }
     tile.bind(i);continue;
    }
    FrameLayout c=bindCell(i,(FrameLayout)line.getChildAt(k),size);
    if(c.getParent()==null){
     LinearLayout.LayoutParams lp=new LinearLayout.LayoutParams(size,size);
     lp.leftMargin=margin;line.addView(c,lp);
    }else{
     LinearLayout.LayoutParams lp=(LinearLayout.LayoutParams)c.getLayoutParams();
     if(lp.width!=size||lp.height!=size||lp.leftMargin!=margin){
      lp.width=lp.height=size;lp.leftMargin=margin;c.setLayoutParams(lp);
     }
    }
   }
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
     if(child instanceof PhotoCell&&child.getTag() instanceof Vault.Item)
      ((PhotoCell)child).overlay((Vault.Item)child.getTag(),child.getWidth());
    }
   }
  }
  // A photo normally needs only its image. Create overlays on demand and
  // retain them with this recycled cell, never in an activity-wide pool.
  final class PhotoCell extends FrameLayout{
   final Motion.PreviewImage image=new Motion.PreviewImage(Main.this);
   TextView play,keep,check;
   ImageButton star;
   int tint,index;
   PhotoCell(){
    super(Main.this);setClipToOutline(true);
    image.setScaleType(ImageView.ScaleType.CENTER_CROP);addView(image);
    setOnClickListener(v->{if(current())toggleItem(index);});
    setOnLongClickListener(v->{if(current())((PinchGrid)grid).beginDrag(index);return true;});
   }
   boolean current(){return index<shown.size()&&getTag()==shown.get(index);}
   void style(){
    if(tint==placeholder)return;
    tint=placeholder;
    setBackground(fill(placeholder,aurora?10:6));
    if(play!=null)play.setBackground(fill(aurora?0x99101333:0x990c1614,5));
    if(keep!=null)keep.setBackground(fill(aurora?0xea4639ae:0xe51d5543,6));
   }
   TextView video(){
    if(play==null){
     play=text("",11,white,true);play.setMaxLines(1);pad(play,5,3);
     play.setBackground(fill(aurora?0x99101333:0x990c1614,5));
     LayoutParams lp=new LayoutParams(-2,-2,Gravity.BOTTOM|Gravity.RIGHT);lp.setMargins(0,0,dp(5),dp(5));addView(play,1,lp);
    }
    play.setVisibility(VISIBLE);return play;
   }
   void overlay(Vault.Item x,int width){
    boolean heart=favorite(x),select=selection.active;
    boolean showHeart=heart&&!select;
    if(showHeart&&star==null){
     star=icon(HEART_BADGE,"已收藏",()->{});star.setClickable(false);star.setFocusable(false);
     star.setScaleType(ImageView.ScaleType.FIT_CENTER);pad(star,3,3);star.setBackground(fill(0xa0181f22,12));
     star.setImportantForAccessibility(View.IMPORTANT_FOR_ACCESSIBILITY_NO);
     LayoutParams fp=new LayoutParams(dp(22),dp(22),Gravity.TOP|Gravity.RIGHT);
     fp.setMargins(0,dp(4),dp(4),0);addView(star,fp);
    }
    if(star!=null)star.setVisibility(showHeart?VISIBLE:GONE);
    image.setContentDescription(heart?x.name+"，已收藏":x.name);
    boolean showKeep=kept(x)&&!(select?cols>=4:heart&&width<dp(64));
    if(showKeep){
     if(keep==null){
      keep=text("",12,white,true);pad(keep,6,3);keep.setBackground(fill(aurora?0xea4639ae:0xe51d5543,6));
      LayoutParams kp=new LayoutParams(-2,-2,Gravity.TOP|Gravity.LEFT);kp.setMargins(dp(4),dp(4),0,0);addView(keep,play==null?1:2,kp);
     }
     boolean doc=suspect(x);
     String label=doc?"疑似证件":"保留";
     keep.setContentDescription(label);
     keep.setText(cols>4||keep.getPaint().measureText(label)>width-dp(select||heart?46:18)?(doc?"证":"留"):label);
    }
    if(keep!=null)keep.setVisibility(showKeep?VISIBLE:GONE);
    boolean chosen=select&&selection.has(x.tag);
    setSelected(chosen);image.setAlpha(chosen?.67f:1f);
    if(!select){if(check!=null)check.setVisibility(GONE);return;}
    if(check==null){
     check=text("",16,white,true);check.setGravity(Gravity.CENTER);
     check.setTextSize(TypedValue.COMPLEX_UNIT_DIP,15);
     LayoutParams cp=new LayoutParams(dp(24),dp(24),Gravity.TOP|Gravity.RIGHT);cp.setMargins(0,dp(4),dp(4),0);addView(check,cp);
     check.setBackground(fill(0x60000000,24));
    }
    check.setVisibility(VISIBLE);check.setTextColor(accentInk);check.setText(chosen?"✓":"");
    GradientDrawable circle=(GradientDrawable)check.getBackground();
    circle.setColor(chosen?green:0x60000000);circle.setStroke(dp(2),white);
    check.setContentDescription(chosen?"已选":"未选");
   }
  }
  FrameLayout bindCell(int i,FrameLayout old,int size){
   PhotoCell cell=old instanceof PhotoCell?(PhotoCell)old:new PhotoCell();
   cell.style();cell.index=i;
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
   cell.setAlpha(1f);cell.setTag(x);cell.overlay(x,size);
   Bitmap thumb=cache.get(x.key());
   Bitmap initial=thumb==null?fallback(x.key()):thumb;
   iv.setImageBitmap(initial);
   if(thumb==null){
    if(initial==null&&!grid.isPressed())iv.cold=skeletons.offer(iv,green);
    requestPreview(x,false,()->x.key().equals(iv.getTag())&&!GridScale.compact(cols),iv::arrived);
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
 void note(String s){((Motion.Counter)progress).update(s);progress.setVisibility(s.isEmpty()?View.GONE:View.VISIBLE);}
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
  releaseCards();
  handler.removeCallbacks(checkAppearance);
  handler.post(checkAppearance);
  if(filters!=null&&find!=null){
   alignSearch();renderedTab=-1;nav();
  }
  if(viewer!=null&&photo!=null){
   refreshFilm();updateViewerDate();
   if(infoShade!=null){
    FrameLayout shade=infoShade;
    viewerBody.post(()->{if(infoShade==shade&&viewer!=null){endInfo();showInfo();}});
   }
  }
 }
 protected void onResume(){super.onResume();updateDay();}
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
  boolean paired=!vault.token().isEmpty();
  Dialog d=sectionDialog(3);
  ScrollView scroll=new ScrollView(this);scroll.setBackgroundColor(bg);
  LinearLayout body=row(true);pad(body,16,0);scroll.addView(body);
  subHeader(body,d,"连接电脑");
  LinearLayout hero=row(true);hero.setBackground(fill(pale,20));pad(hero,20,21);
  TextView state=text(online?"电脑已连接":paired?"已保存配对":"首次连接",21,green,true);
  TextView hint=counter(online?"可以查看原图、播放视频和搜索画面。":paired?"优先连接局域网，连不上时自动尝试已保存的 Tailscale 地址。":"在电脑相册点「连接手机」，开启只读连接。",16,fg,false);
  hint.setLineSpacing(dp(4),1);hint.setPadding(0,dp(9),0,0);
  hero.addView(state);hero.addView(hint);
  LinearLayout.LayoutParams heroSpace=new LinearLayout.LayoutParams(-1,-2);
  heroSpace.topMargin=dp(12);body.addView(hero,heroSpace);
  TextView recent=button("最近连接  ›",false,()->{});
  Runnable refreshRecent=()->{
   String last=vault.address();
   recent.setVisibility(vault.token().isEmpty()||vault.recentAddresses().isEmpty()?View.GONE:View.VISIBLE);
   recent.setText("最近连接  ·  "+(Tunnel.overlay(last)?"Tailscale":"局域网")+"  ›");
  };
  refreshRecent.run();
  LinearLayout.LayoutParams recentSpace=new LinearLayout.LayoutParams(-1,lineHeight(48,15,20));
  recentSpace.topMargin=dp(10);body.addView(recent,recentSpace);
  LinearLayout settings=row(true);
  TextView more=button(paired?"更换电脑或网络  ›":"填写配对信息",false,()->{});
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
   wifi.setText(remote?"Tailscale 异地浏览 · 两端需接入同一网络。查看原图和更新预览会消耗流量。":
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
   actionSpace.bottomMargin=dp(8);actions.addView(task,actionSpace);
  }
  more.setVisibility(paired?View.VISIBLE:View.GONE);
  more.setOnClickListener(v->{
   boolean open=settings.getVisibility()!=View.VISIBLE;
   settings.setVisibility(open?View.VISIBLE:View.GONE);more.setText(open?"收起设置":"更换电脑或网络  ›");
   if(!open){ip.setText(vault.address());pin.setText("");}
   else addressHint.run();
  });
  if(paired){
   LinearLayout wake=section(body,"手机唤起");
   TextView explanation=text("本机编号  "+Wake.label(vault.token())+"\n电脑开启待命后，查看原图时自动连接。外出时两端需连接 Tailscale，流量仅限读取。",15,fg,false);
   pad(explanation,16,12);wake.addView(explanation);
   TextView disconnect=button("断开连接",false,()->{
    if(busy||checking){toast("请等待当前操作结束");return;}
    busy=true;handler.removeCallbacks(reconnect);
    jobs.execute(()->{
     try{new Wireless(this).send(vault.address(),"wake/close",new JSONObject());}catch(Exception ignored){}
     vault.wake.reset();vault.tunnel.stop();
     ui(()->{busy=false;online=false;deck.invalidatePage(4);state.setText("已断开");hint.setText("离线预览仍可用，查看原图时重新连接。");});
    });
   });
   wake.addView(disconnect,new LinearLayout.LayoutParams(-1,actionHeight));
  }
  LinearLayout help=section(body,"导入手机原件");
  TextView tips=text("接上数据线，在电脑「连接手机 → 数据线同步」开始。手机中的原件会保留。",16,fg,false);
  tips.setLineSpacing(dp(4),1);pad(tips,17,16);help.addView(tips);
  for(TextView btn:new TextView[]{main,retry}){
   final boolean sync=btn==main;
   btn.setOnClickListener(v->{
    if(busy)return;
    boolean automatic=!picked[0]&&settings.getVisibility()!=View.VISIBLE&&!vault.token().isEmpty();
    String host=automatic?vault.address():ip.getText().toString().trim(),code=automatic?"":pin.getText().toString().trim();
    if(!android.util.Patterns.IP_ADDRESS.matcher(host).matches()||host.contains(":")){ip.setError("请填写电脑上的 IPv4 地址");return;}
    if((vault.token().isEmpty()||!code.isEmpty())&&code.length()!=8){pin.setError("请输入 8 位配对码");return;}
    busy=true;vault.wake.disconnected=false;state.setText("正在连接…");hint.setText("请保持电脑已登录，并打开相册或启用待命。");
    main.setEnabled(false);retry.setEnabled(false);more.setEnabled(false);
    ip.setEnabled(false);pin.setEnabled(false);route.setEnabled(false);recent.setEnabled(false);
    jobs.execute(()->{
     boolean connected=false;
     try{
      String network;
      if(automatic)network=vault.autoConnect(true);
      else{vault.connect(host,code);network=Tunnel.overlay(host)?"Tailscale":"局域网";}
      connected=true;
      new Books(this).refresh(null);
      ui(()->{online=true;ip.setText(vault.address());pin.setText("");state.setText("电脑已连接 · "+network);hint.setText(sync?"正在核对离线预览…":"现在可以查看原图和视频。");
       settings.setVisibility(View.GONE);more.setVisibility(View.VISIBLE);more.setText("更换电脑或网络  ›");main.setText("更新离线预览");retry.setText("检查连接");});
      if(sync){
       int count=vault.sync((a,b)->ui(()->((Motion.Counter)hint).update("正在补齐预览  "+a+" / "+b)));
       try{updateDocs(true);}catch(Exception ignored){}
       try{loadPeople(vault.people());}catch(Exception ignored){}
       try{loadAreas(true);}catch(Exception ignored){}
       ui(()->{reloadPreviews();note("");synced((View)hint.getParent());hint.setText("已核对 "+vault.list.size()+" 项，补齐 "+count+" 项预览。");});
      }
     }catch(Exception e){
      final boolean linked=connected;
      boolean routeFailed=Tunnel.overlay(host)&&(e instanceof SocketTimeoutException||e instanceof SocketException);
      ui(()->{
       if(!linked&&settings.getVisibility()!=View.VISIBLE)ip.setText(vault.address());
       online=linked;state.setText(linked?"预览同步未完成":"暂时连不上电脑");
       hint.setText(automatic&&!linked&&(e instanceof SocketException||e instanceof SocketTimeoutException)?"请确认电脑已开启只读连接。异地时请检查手机 Tailscale 是否已连接。":routeFailed?"请确认两端的 Tailscale 已连接，电脑已开启异地只读连接，并核对地址。":reason(e));});
     }finally{ui(()->{busy=false;main.setEnabled(true);retry.setEnabled(true);more.setEnabled(true);
      ip.setEnabled(true);pin.setEnabled(true);route.setEnabled(true);recent.setEnabled(true);refreshRecent.run();if(!foreground)vault.tunnel.stop();});}
    });
   });
  }
  d.setContentView(scroll);d.show();
 }
 Dialog viewer;
 TextView status,action,details,viewerDate,audio;
 ImageButton backButton,infoButton,previousButton,nextButton;
 FrameLayout viewerBody;
 LinearLayout controls,viewerTop,viewerBottom,viewerTitle,film,viewerNav;
 TextView enhanceButton;
 ColorDrawable viewerBackdrop;
 boolean chromeHidden;
 float reveal;
 View returningTile;
 volatile int filmGeneration;
 final int DOWN=0,INFO=1,PREV=2,NEXT=3,HEART_BADGE=5;
 ImageButton icon(int type,String label,Runnable task){
  ImageButton b=new ImageButton(this);
  b.setContentDescription(label);b.setOnClickListener(v->task.run());b.setPadding(0,0,0,0);
  b.setImageDrawable(new Drawable(){
   final Paint p=new Paint(Paint.ANTI_ALIAS_FLAG);
   final Path path=new Path();
   public int getIntrinsicWidth(){return dp(25);}
   public int getIntrinsicHeight(){return dp(25);}
   public void draw(Canvas c){
    c.save();c.translate(getBounds().left,getBounds().top);
    c.scale(getBounds().width()/24f,getBounds().height()/24f);
    p.setStyle(Paint.Style.STROKE);p.setColor(green);p.setStrokeWidth(1.9f);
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
    }else{
     if(type==DOWN)c.rotate(-90,12,12);
     if(type==NEXT)c.rotate(180,12,12);
     path.reset();path.moveTo(15,5.5f);path.lineTo(8.5f,12);path.lineTo(15,18.5f);c.drawPath(path,p);
    }
    c.restore();
   }
   public void setAlpha(int a){p.setAlpha(a);}
   public void setColorFilter(ColorFilter filter){p.setColorFilter(filter);}
   public int getOpacity(){return PixelFormat.TRANSLUCENT;}
  });
  return b;
 }
 void viewerButton(TextView v,boolean primary){
  v.setTextColor(primary?accentInk:green);
  v.setBackground(fill(primary?green:pale,24));
 }
 void styleViewer(){
  viewerBackdrop.setColor(bg);
  viewerDate.setTextColor(fg);details.setTextColor(muted);status.setTextColor(fg);
  int glass=(surface&0xffffff)|0xf2000000;
  viewerTitle.setBackground(fill(glass,26));viewerNav.setBackgroundColor(Color.TRANSPARENT);action.setBackground(fill(glass,24));
  status.setBackground(fill(glass,18));action.setTextColor(green);
  enhanceButton.setBackground(fill(glass,24));enhanceButton.setTextColor(green);
  for(ImageButton b:new ImageButton[]{backButton,infoButton,previousButton,nextButton,heartButton}){
   b.setBackground(new RippleDrawable(android.content.res.ColorStateList.valueOf((green&0xffffff)|0x26000000),
    fill(glass,26),fill(white,26)));
   b.invalidate();
  }
  if(controls!=null){
   controls.setBackgroundColor((surface&0xffffff)|0xee000000);
   viewerButton(pause,true);viewerButton(audio,true);
   android.content.res.ColorStateList tint=android.content.res.ColorStateList.valueOf(green);
   timeline.setThumbTintList(tint);timeline.setProgressTintList(tint);
   timeline.setProgressBackgroundTintList(android.content.res.ColorStateList.valueOf(line));
  }
  Window w=viewer.getWindow();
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
 TextView pause;
 int at;
 volatile int epoch;
 List<Vault.Item> sequence;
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
  viewerBody=new FrameLayout(this);viewerBody.setMotionEventSplittingEnabled(false);
  viewerBody.setBackground(viewerBackdrop=new ColorDrawable(bg));
  stage=new PhotoStage();viewerBody.addView(stage,new FrameLayout.LayoutParams(-1,-1));
  viewerTop=row(false);pad(viewerTop,14,10);
  add(viewerTop,backButton=icon(DOWN,"返回相册",this::closePhoto),dp(48),dp(48),0,0);
  viewerTitle=row(true);viewerTitle.setGravity(Gravity.CENTER);pad(viewerTitle,15,6);
  viewerDate=text("",15,fg,true);viewerDate.setSingleLine();viewerDate.setEllipsize(TextUtils.TruncateAt.END);
  details=text("",12,muted,false);details.setGravity(Gravity.CENTER);details.setMaxLines(1);
  viewerTitle.addView(viewerDate);viewerTitle.addView(details,new LinearLayout.LayoutParams(-1,-2));
  LinearLayout center=row(false);center.setGravity(Gravity.CENTER);center.addView(viewerTitle);
  add(viewerTop,center,0,-2,1,0);
  enhanceButton=button("增强",false,()->{
   if(sequence!=null&&player==null&&stage.idle())new Enhancement(this,sequence.get(at)).show();
  });
  pad(enhanceButton,6,0);enhanceButton.setTextSize(14);
  add(viewerTop,enhanceButton,dp(56),dp(46),0,2);
  add(viewerTop,infoButton=icon(INFO,"照片详情",this::showInfo),dp(48),dp(48),0,0);
  viewerTitle.setOnClickListener(v->showInfo());
  viewerBody.addView(viewerTop,new FrameLayout.LayoutParams(-1,-2,Gravity.TOP));
  viewerBottom=row(true);viewerBottom.setGravity(Gravity.CENTER_HORIZONTAL);pad(viewerBottom,10,10);
  status=text("",14,fg,false);status.setGravity(Gravity.CENTER);pad(status,12,6);
  status.setMaxLines(3);status.setEllipsize(TextUtils.TruncateAt.END);
  viewerBottom.addView(status);
  film=new FilmStrip();film.setGravity(Gravity.CENTER);viewerBottom.addView(film);
  viewerNav=row(false);pad(viewerNav,4,1);
  viewerNav.setShowDividers(LinearLayout.SHOW_DIVIDER_MIDDLE);
  GradientDrawable gap=fill(Color.TRANSPARENT,0);gap.setSize(dp(4),1);viewerNav.setDividerDrawable(gap);
  add(viewerNav,previousButton=icon(PREV,"上一项",()->stage.step(-1)),dp(48),dp(48),0,0);
  action=button("",false,this::openOriginal);
  action.setOnLongClickListener(v->{
   if(sequence==null||player!=null||!v.isEnabled()||!stage.idle())return false;
   Vault.Item x=sequence.get(at);
   if(x.enhanced()){nextEnhanced=false;openOriginal();return true;}
   if(!x.phoneMovie()||vault.token().isEmpty())return false;
   compatible(x);return true;
  });action.setBackgroundColor(Color.TRANSPARENT);
  action.setMaxLines(1);action.setEllipsize(TextUtils.TruncateAt.END);pad(action,6,0);add(viewerNav,action,dp(114),dp(48),0,0);
  add(viewerNav,heartButton=icon(HEART,"加入个人收藏",this::toggleFavorite),dp(48),dp(48),0,0);
  add(viewerNav,nextButton=icon(NEXT,"下一项",()->stage.step(1)),dp(48),dp(48),0,0);
  add(viewerBottom,viewerNav,-2,-2,0,3);
  viewerBody.addView(viewerBottom,new FrameLayout.LayoutParams(-1,-2,Gravity.BOTTOM));
  viewer.setContentView(viewerBody);
  viewer.setOnKeyListener((d,key,event)->{
   if(key!=KeyEvent.KEYCODE_BACK)return false;
   if(event.getAction()==KeyEvent.ACTION_UP&&!event.isCanceled()){if(infoShade!=null)hideInfo();else closePhoto();}
   return true;
  });
  viewer.setOnDismissListener(d->{
   endInfo();heartButton=null;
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
   film.removeAllViews();stage=null;viewerBody=null;viewerTop=viewerBottom=viewerTitle=viewerNav=film=null;
   backButton=infoButton=previousButton=nextButton=null;action=details=viewerDate=status=pause=null;timeline=null;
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
  message("正在查找相似照片…");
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
  int available=getResources().getDisplayMetrics().widthPixels-dp(162);
  viewerDate.setText(viewerDate.getPaint().measureText(date)>available?day:date);
 }
 void caption(){
  Vault.Item x=sequence.get(at);
  markHeart(heartButton,favorite(x));
  updateViewerDate();
  details.setText((at+1)+" / "+sequence.size());
  retryClip=null;
  enhanceButton.setVisibility(x.video||x.enhanced()?View.GONE:View.VISIBLE);
  nextEnhanced=x.enhanced();
  action.setEnabled(true);action.setText(x.video?"播放视频":nextEnhanced?"查看增强版":"查看原图");
  previousButton.setEnabled(at>0);nextButton.setEnabled(at+1<sequence.size());
  previousButton.setAlpha(at>0?1f:.3f);nextButton.setAlpha(at+1<sequence.size()?1f:.3f);
  message(x.phoneMovie()?"若没有画面或声音，长按播放视频可兼容播放":x.enhanced()?"增强版预览 · 长按下方按钮查看原图":"");backdrop(0);refreshFilm();
  if(!((FilmStrip)film).tracking)followPhoto();
 }
 void message(String s){
  status.setText(s);status.setVisibility(s.isEmpty()?View.GONE:View.VISIBLE);
 }
 // While scrubbing, keep the tile positions fixed. The strip recenters once on release.
 class FilmStrip extends LinearLayout{
  int start;
  boolean tracking;
  FilmStrip(){super(Main.this);setOrientation(HORIZONTAL);}
  @Override public boolean onInterceptTouchEvent(MotionEvent e){
   if(e.getActionMasked()==MotionEvent.ACTION_DOWN)
    return photo!=null&&stage!=null&&stage.idle()&&getChildCount()>0;
   return tracking;
  }
  @Override public boolean onTouchEvent(MotionEvent e){
   int action=e.getActionMasked();
   if(action==MotionEvent.ACTION_DOWN)tracking=true;
   if(!tracking||stage==null||photo==null||film!=this)return false;
   if(e.getPointerCount()>1||action==MotionEvent.ACTION_CANCEL){
    tracking=false;refreshFilm();followPhoto();return true;
   }
   if(action==MotionEvent.ACTION_MOVE||action==MotionEvent.ACTION_UP){
    for(int j=0;j<getChildCount();j++){
     View tile=getChildAt(j);
     if(e.getX()<tile.getLeft()||e.getX()>=tile.getRight())continue;
     int target=start+j;
     if(target!=at&&target<sequence.size()&&stage.idle())display(target);
     break;
    }
   }
   if(action==MotionEvent.ACTION_UP){tracking=false;refreshFilm();followPhoto();}
   return true;
  }
  void highlight(){
   for(int j=0;j<getChildCount();j++){
    FrameLayout tile=(FrameLayout)getChildAt(j);
    boolean active=start+j==at;
    if(active!=tile.isSelected()){
     tile.setSelected(active);
     ImageView iv=(ImageView)tile.getChildAt(0);
     ((GradientDrawable)iv.getForeground()).setStroke(dp(active?2:1),active?green:0x88ffffff);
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
   ImageView iv=new ImageView(Main.this);iv.setScaleType(ImageView.ScaleType.CENTER_CROP);
   GradientDrawable border=fill(Color.TRANSPARENT,9);border.setStroke(dp(1),0x88ffffff);
   iv.setBackground(fill(placeholder,9));iv.setForeground(border);iv.setClipToOutline(true);
   tile.addView(iv,new FrameLayout.LayoutParams(dp(46),dp(46),Gravity.CENTER));
   tile.setOnClickListener(v->{
    int slot=indexOfChild(v);
    if(slot>=0&&film==this&&stage.idle()&&photo!=null&&start+slot!=at)display(start+slot);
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
   while(getChildCount()<count)addView(newSlot(),new LinearLayout.LayoutParams(dp(48),dp(54)));
   final int generation=filmGeneration;
   for(int j=0;j<count;j++){
    int index=first+j;
    Vault.Item item=sequence.get(index);
    FrameLayout tile=(FrameLayout)getChildAt(j);
    if(tile.getTag()==item)continue;
    tile.setTag(item);tile.setContentDescription("第 "+(index+1)+" 项，"+item.name);
    ImageView iv=(ImageView)tile.getChildAt(0);
    iv.setImageBitmap(fallback(item.key()));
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
  if(count<=1||getResources().getConfiguration().screenHeightDp<460||photo==null){filmGeneration++;film.removeAllViews();film.setVisibility(View.GONE);return;}
  film.setVisibility(View.VISIBLE);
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
  int serial=epoch;action.setEnabled(false);message(enhanced?"正在从电脑读取增强版…":"正在连接电脑并读取原图…");
  media.execute(()->{
   try{
    Bitmap b=vault.picture(x,enhanced,()->epoch==serial);
    ui(()->{if(epoch==serial&&photo!=null&&!photo.closing){
     online=true;deck.invalidatePage(4);photo.put(b);
     message((enhanced?"增强版":"原图")+"预览  ·  双指缩放或双击");
     nextEnhanced=x.enhanced()&&!enhanced;
     action.setText(nextEnhanced?"查看增强版":enhanced?"查看原图":"已打开原图");
     action.setEnabled(x.enhanced());
    }});
   }catch(Throwable e){ui(()->{if(epoch==serial){
    if(enhanced){nextEnhanced=false;action.setText("查看原图");message("增强版暂不可用，请更新预览或查看原图");}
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
   animateTo(230,a->{
    float t=a.getAnimatedFraction();
    pose.scale=scale+(end-scale)*t;pose.x=sx+(x-sx)*t;pose.y=sy+(y-sy)*t;
    adjust();backdrop(start*(1-t));
   },()->{
    dragging=false;pose.scale=end;pose.x=x;pose.y=y;adjust();backdrop(0);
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
   animateTo(open?275:235,frame,()->{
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
  controls=null;audio=null;
  handler.removeCallbacks(tick);
  if(video!=null){video.close();video=null;}
  if(player!=null){MediaPlayer p=player;player=null;media.execute(()->{try{p.release();}catch(Exception ignored){}});}
 }
 long playbackNotice;
 final Runnable tick=new Runnable(){
  public void run(){
   if(player==null)return;
   try{
    int position=player.getCurrentPosition();
    if(!timeline.isPressed())timeline.setProgress(position);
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
  message("电脑正在转换这段视频，原件会保留…");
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
   retryClip=x;action.setText("兼容播放");
   message("手机未能直接播放，可让电脑临时转换这段视频");
  }else message("视频读取失败，请检查连接或在电脑上播放");
 }
 void play(Vault.Item x){play(x,null);}
 void play(Vault.Item x,byte[] clip){
  if(player!=null){display(at);return;}
  final int serial=++epoch;
  stage.clearPages();filmGeneration++;film.removeAllViews();film.setVisibility(View.GONE);
  stage.setPadding(0,dp(68),0,dp(104));
  message("正在连接电脑，按需加载视频…");action.setText("返回首帧");
  TextureView screen=new TextureView(this);
  stage.addView(screen,new FrameLayout.LayoutParams(-1,-1,Gravity.CENTER));
  controls=row(false);pad(controls,8,4);
  pause=button("暂停",true,()->{if(player!=null)try{if(player.isPlaying()){player.pause();pause.setText("播放");}else{player.start();pause.setText("暂停");}}catch(Exception ignored){}});
  pause.setEnabled(false);controls.addView(pause);timeline=new SeekBar(this);timeline.setEnabled(false);add(controls,timeline,0,dp(45),1,2);
  audio=button("开启声音",true,()->{});audio.setEnabled(false);controls.addView(audio);
  audio.setOnClickListener(v->{
   if(player==null||epoch!=serial)return;
   boolean enable=!audio.isSelected();
   try{player.setVolume(enable?1f:0f,enable?1f:0f);audio.setSelected(enable);audio.setText(enable?"静音":"开启声音");}catch(IllegalStateException ignored){}
  });
  stage.addView(controls,new FrameLayout.LayoutParams(-1,-2,Gravity.BOTTOM));styleViewer();
  timeline.setOnSeekBarChangeListener(new SeekBar.OnSeekBarChangeListener(){
   public void onProgressChanged(SeekBar b,int v,boolean u){}
   public void onStartTrackingTouch(SeekBar b){}
   public void onStopTrackingTouch(SeekBar b){if(player!=null&&timeline==b&&b.isEnabled())try{player.seekTo(b.getProgress());}catch(IllegalStateException ignored){}}
  });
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
      timeline.setMax(mp.getDuration());timeline.setEnabled(true);pause.setEnabled(true);
      message((clip==null?"在线播放":"兼容播放")+"  ·  "+mp.getVideoWidth()+" × "+mp.getVideoHeight());mp.start();handler.post(tick);
     });
     p.setOnCompletionListener(mp->{if(mp==player)pause.setText("重播");});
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
 protected void onPause(){try{if(player!=null&&pause!=null&&pause.isEnabled()&&player.isPlaying()){player.pause();pause.setText("播放");}}catch(IllegalStateException ignored){}super.onPause();}
 public void onTrimMemory(int level){
  super.onTrimMemory(level);
  if(level>=TRIM_MEMORY_RUNNING_LOW){
   gridChoices=null;if(activeCard==null)backupPanel=null;
   cache.trimToSize(cache.maxSize()/3);tiles.trimToSize(tiles.maxSize()/3);microTiles.trimToSize(microTiles.maxSize()/3);
  }
  if(level>=TRIM_MEMORY_BACKGROUND&&vault!=null&&!images.isShutdown())images.execute(vault::closeTiles);
 }
 protected void onStop(){
  releaseCards();
  pausedPreviews=true;
  unregisterReceiver(clockChange);handler.removeCallbacks(dayTick);
  if(grid!=null)((PinchGrid)grid).endDrag(true);if(spaceTask!=null)spaceTask.stopped=true;clearReview();foreground=false;handler.removeCallbacks(reconnect);
  if(cm!=null&&callback!=null)try{cm.unregisterNetworkCallback(callback);}catch(Exception ignored){}
  if(vault!=null&&!busy)vault.tunnel.stop();super.onStop();
 }

 protected void onDestroy(){releaseCards();handler.removeCallbacks(checkAppearance);if(vault!=null)vault.tunnel.stop();if(sectionDialog!=null)sectionDialog.dismiss();
  if(spacePopup!=null)spacePopup.dismiss();
  if(viewer!=null){epoch++;release();viewer.dismiss();}
  clearPreviews();if(grid instanceof PinchGrid)((PinchGrid)grid).resetZoom();
  jobs.shutdownNow();images.shutdownNow();media.shutdown();super.onDestroy();}


 Guide guide;
 void tour(){
  if(guide!=null)return;
  search.clearFocus();
  getSystemService(android.view.inputmethod.InputMethodManager.class).hideSoftInputFromWindow(root.getWindowToken(),0);
  guide=new Guide();
  addContentView(guide,new ViewGroup.LayoutParams(-1,-1));
 }
 void endTour(){
  if(guide!=null){Guide old=guide;guide=null;if(old.getParent() instanceof ViewGroup)((ViewGroup)old.getParent()).removeView(old);}
 }
 @Override public void onBackPressed(){if(deck.slot==HomeSwipe.AI&&deck.assistant!=null&&deck.assistant.showingHistory&&deck.assistant.current!=null){deck.assistant.render(deck.assistant.current);return;}if(activeCard!=null)activeCard.close();else if(closingCard!=null)closingCard.remove();else if(guide!=null)endTour();else if(selection.active)stopSelection();else if(find.getVisibility()==View.VISIBLE){search.setText("");hideSearch();}else if(deck.detail>=0)deck.open(deck.detail);else if(deck.slot!=home()||deck.mainGrid()&&tab!=(home()==3?6:0))deck.open(home());else super.onBackPressed();}
 class Guide extends FrameLayout{
  int step;
  final class Tip {
   final String title,description;
   final java.util.function.Supplier<View> target;
   Tip(String title,String description,java.util.function.Supplier<View> target){
    this.title=title;this.description=description;this.target=target;
   }
  }
  int newsCount=visiblePage(HomeSwipe.AI)?11:10;
  final Tip[] tips;
  final Tip[] allTips={
   new Tip("把几年的照片放进一屏","跨照片双指捏合，或点「列」。8 至 12 列按月，16 和 20 列按年。12 列以上轻点小图，会展开到 5 列并框出刚才的位置。多选时轻点仍是勾选。",()->colButton),
   new Tip("按年、月、日找照片","点「列」可选大小拼贴、等高变宽、瀑布流或规则网格。照片与相册分别记忆，月、年总览放大后恢复所选布局。长截图看不全，点「显示完整照片」。搜索里点「近7天」可保留已经输入的地点。",()->colButton),
   new Tip("捏小照片，回到网格","在 1 到 6 列的同一张缩略图上双指张开，进入大图。双指往里捏，先恢复全图。继续捏小或下拉可回网格。双指转动可旋转 90°。上滑详情可镜像或复位，不改原图。",this::photoTarget),
   new Tip("拖着底片挑一张","看大图时，在底部一排小照片上按住左右滑动，大图会跟着切换。滑到喜欢的那张再松手。看不到底片时，轻点照片显示按钮。",this::photoTarget),
   new Tip("回到拍摄的那一天","在未放大的照片上往上滑，或点右上角的信息按钮。点「查看当天」回看同一天的照片，点「所在相册」看同一目录。下拉卡片即可收起。",this::photoTarget),
   new Tip("用照片找相似画面","上滑打开照片详情，点「查找相似照片」。第一次需要连接电脑并完成画面分析。有了结果后，离线也能查看这张照片上次的结果。",this::photoTarget),
   new Tip("喜欢就点爱心","大图下方点爱心，或多选后点爱心批量收藏。在「照片 → 筛选 → 个人收藏」里找回。收藏只存在这台手机，和「保留」分别管理，释放空间会跳过收藏项。",this::photoTarget),
   new Tip("把截屏暂时藏起来","在「照片」页点「筛选」，打开「主图库隐藏截屏」。以后在「筛选 → 截屏」里仍然能看。只改变显示，不会删除文件。",()->extra),
   new Tip("往年的今天拍了什么","点「搜索」，再选「往年今日」，就能找到往年同月同日的照片。也可以点「今天」或「昨天」快速切换。",()->findButton),
   new Tip("用 AI 挑照片","在电脑「连接手机 → Wi-Fi 备份」授权此手机。点底部「AI」，试试“找海边日落”，再说“只看去年”。点候选看大图，长按排除。授权模型后发送文字可能计费。",()->destination(HomeSwipe.AI)),
   new Tip("从手机增强照片","连接同一局域网，在电脑「连接手机 → Wi-Fi 备份」点「允许本机助手」。单张照片点右上角「增强」。选模式、开始预览，点图切换对比，确认后保存到电脑。关闭后从同一张照片取回。",this::photoTarget),
   new Tip("相册管理","照片、相册和管理始终显示。在「页面显示」里可以开关人物、保留和 AI。电脑点「连接手机」，首次填地址和配对码。要备份原件，两端点「Wi-Fi 备份」，电脑先开启接收，手机点「立即上传」。不会删除手机照片。",()->destination(4)),
   new Tip("调整网格","在 1 到 6 列时，对着一张缩略图双指张开可看大图。跨照片开合可切换 1 到 20 列。日常浏览用 3 到 6 列，快速翻看可用月度或年度总览。",()->colButton),
   new Tip("按日期或画面搜索","点搜索，输入名字、日期或文件夹。点「搜画面」可让电脑找猫、海边或合照。",()->findButton),
   new Tip("按目录浏览","点「相册 → 新建相册」，选照片后点「加入相册」。电脑在「连接手机 → Wi-Fi 备份」允许相册同步后，重新连接或点「同步相册」。在「照片」页点「筛选」，可看个人收藏、视频或截屏，也可以在主图库隐藏截屏。",()->destination(1)),
   new Tip("按人物浏览","点头像查看合照。可以搜人名，命名和纠正分组在电脑上操作。",()->destination(2)),
   new Tip("按年月滑动","向上滚动时，日期和地点停在顶部，下一天的标题会把它推走。跨日自动更新。上下拖动右侧滑块可跳转到相应月份。按相似度排序时隐藏滑块。",()->months),
   new Tip("批量保留","长按照片后滑动连选，滑回可缩短范围，靠近上下边缘自动滚动。从已选照片起滑可取消一段。也可先点「选择」再横滑。",()->chooseButton),
   new Tip("取消保留","进入「保留」，点「选择」后勾选多项，点「取消保留」。只移除标记，不会删除原件。也可在这里复核疑似证件。",()->destination(3)),
   new Tip("跨设备删除同步","用 USB 连接电脑，在电脑「相册管理 → 跨设备删除同步」发起。手机长按预览、勾选并交给系统确认。保留项会跳过。",()->destination(4)),
   new Tip("核对后释放空间","在「管理 → 释放空间」检查备份，再选择日期和类别。请复核证件，继续并在系统确认后会永久删除选中的手机原件。",()->destination(4)),
   new Tip("看原图和视频","轻点照片隐藏或显示按钮，左右滑动翻页。查看电脑上的原图或播放视频，需要先连上电脑。离线时仍然可以浏览已同步的预览。",this::photoTarget)
  };
  LinearLayout card=row(true);
  final ScrollView scroll=new ScrollView(Main.this);
  TextView counter=text("",13,green,true),heading=text("",20,fg,true),body=text("",15,fg,false),prev,next,chapter;
  Guide(){
   super(Main.this);setClickable(true);setWillNotDraw(false);
   ArrayList<Tip> list=new ArrayList<>();
   final int[] target={-1,-1,-1,-1,-1,-1,-1,-1,-1,HomeSwipe.AI,-1,4,-1,-1,1,2,-1,-1,3,4,4,-1};
   for(int i=0;i<allTips.length;i++){
    int id=target[i];
    if(id>=0&&!visiblePage(id))continue;
    list.add(allTips[i]);
   }
   tips=list.toArray(new Tip[0]);
   card.setBackground(fill(surface,22));pad(card,16,12);
   LinearLayout top=row(false);add(top,counter,0,-2,1,0);
   chapter=button("看基础",false,()->page(step<newsCount?newsCount:0));
   if(newsCount==0)chapter.setVisibility(GONE);
   chapter.setTextSize(14);pad(chapter,8,5);
   int barHeight=lineHeight(40,14,10);
   add(top,chapter,-2,barHeight,0,3);
   TextView skip=button("退出",false,()->endTour());skip.setTextSize(14);pad(skip,12,5);
   add(top,skip,-2,barHeight,0,3);card.addView(top);
   LinearLayout copy=row(true);
   pad(heading,0,6);copy.addView(heading);body.setLineSpacing(dp(3),1);copy.addView(body);
   scroll.addView(copy);add(card,scroll,-1,-2,1,0);
   LinearLayout nav=row(false);
   prev=button("上一步",false,()->page(step-1));
   next=button("下一步",true,()->{if(step+1==tips.length)endTour();else page(step+1);});
   add(nav,prev,0,-2,1,3);add(nav,next,0,-2,1,3);card.addView(nav);
   addView(card);page(0);
  }
  void page(int i){
   if(i<0||i>=tips.length)return;
   step=i;
   boolean recent=i<newsCount;
   counter.setText((recent?"新版  ":"基础  ")+(recent?i+1:i+1-newsCount)+" / "+(recent?newsCount:tips.length-newsCount));
   chapter.setText(recent?"看基础":"看新版");
   heading.setText(tips[i].title);body.setText(tips[i].description);scroll.scrollTo(0,0);
   prev.setVisibility(i==0?INVISIBLE:VISIBLE);next.setText(i+1==tips.length?"完成":"下一步");
   requestLayout();invalidate();announceForAccessibility(tips[i].title+"。"+tips[i].description);
  }
  final RectF hole=new RectF(),bounds=new RectF(),visibleGrid=new RectF();
  final int[] origin=new int[2],location=new int[2];
  final Path mask=new Path(),outline=new Path();
  final Paint paint=new Paint(Paint.ANTI_ALIAS_FLAG);
  final ViewTreeObserver.OnGlobalLayoutListener follow=()->place(false);
  @Override protected void onAttachedToWindow(){
   super.onAttachedToWindow();getViewTreeObserver().addOnGlobalLayoutListener(follow);
  }
  @Override protected void onDetachedFromWindow(){
   getViewTreeObserver().removeOnGlobalLayoutListener(follow);super.onDetachedFromWindow();
  }
  void rect(View v,RectF out){
   v.getLocationInWindow(location);
   int x=location[0]-origin[0],y=location[1]-origin[1];
   out.set(x,y,x+v.getWidth(),y+v.getHeight());
  }
  View photoTarget(){
   if(!grid.isShown())return null;
   rect(grid,visibleGrid);
   visibleGrid.top+=grid.getPaddingTop();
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
     if(!(tag instanceof Vault.Item)||((Vault.Item)tag).video||!tile.isShown())continue;
     rect(tile,bounds);
     if(bounds.isEmpty())continue;
     if(visibleGrid.contains(bounds))return tile;
     if(bounds.intersect(visibleGrid)&&bounds.width()*bounds.height()>bestArea){
      bestArea=bounds.width()*bounds.height();best=tile;
     }
    }
   }
   return best;
  }
  void locate(){
   getLocationInWindow(origin);
   View target=tips[step].target.get();
   if(target==null||!target.isShown()||target.getWidth()==0||target.getHeight()==0){
    bounds.setEmpty();return;
   }
   rect(target,bounds);
   if(target==months){
    float x=bounds.right-dp(13),y=bounds.top+months.y(months.index);
    bounds.set(x-dp(9),y-dp(19),x+dp(9),y+dp(19));
   }else if(target.getTag() instanceof Vault.Item){
    if(!bounds.intersect(visibleGrid)||bounds.height()<Math.min(dp(16),target.getHeight()/2f)){
     bounds.setEmpty();return;
    }
   }
   bounds.inset(-dp(2),-dp(2));
   if(!bounds.intersect(dp(1),dp(1),getWidth()-dp(1),getHeight()-dp(1)))bounds.setEmpty();
  }
  @Override protected void onLayout(boolean changed,int l,int t,int r,int b){place(true);}
  void place(boolean layout){
   int w=getWidth(),h=getHeight();
   if(w<=0||h<=0)return;
   locate();
   GuidePlacement area=GuidePlacement.fit(w,h,(int)bounds.left,(int)bounds.top,(int)bounds.right,(int)bounds.bottom,
     dp(10),dp(12),dp(290),lineHeight(190,58,103));
   if(!area.highlight)bounds.setEmpty();
   if(!layout&&hole.equals(bounds))return;
   hole.set(bounds);
   int width=Math.min(area.width,dp(w>h?520:390));
   card.measure(MeasureSpec.makeMeasureSpec(width,MeasureSpec.EXACTLY),
                MeasureSpec.makeMeasureSpec(area.height,MeasureSpec.AT_MOST));
   int height=card.getMeasuredHeight(),left=area.left+(area.width-width)/2;
   int top=area.top+(area.height-height)/2;
   if(area.highlight&&area.top>=hole.bottom)top=area.top;
   else if(area.highlight&&area.top+area.height<=hole.top)top=area.top+area.height-height;
   card.layout(left,top,left+width,top+height);
   mask.rewind();outline.rewind();
   mask.setFillType(Path.FillType.EVEN_ODD);
   mask.addRect(0,0,w,h,Path.Direction.CW);
   if(!hole.isEmpty()){
    float radius=Math.min(dp(14),Math.min(hole.width(),hole.height())/2);
    outline.addRoundRect(hole,radius,radius,Path.Direction.CW);
    mask.addPath(outline);
   }
   invalidate();
  }
  @Override protected void onDraw(Canvas c){
   paint.setStyle(Paint.Style.FILL);
   paint.setColor(aurora?0xb30e1030:0xb309201c);
   c.drawPath(mask,paint);
   if(!hole.isEmpty()){
    paint.setStyle(Paint.Style.STROKE);paint.setStrokeWidth(dp(2));
    paint.setColor(aurora?0xffb9baff:0xff9deacb);c.drawPath(outline,paint);
   }
  }
 }

 TextView spaceStatus;
 Space spaceTask;
 AlertDialog spacePopup;
 String[] permissions(){return Build.VERSION.SDK_INT>=33?new String[]{"android.permission.READ_MEDIA_IMAGES","android.permission.READ_MEDIA_VIDEO","android.permission.ACCESS_MEDIA_LOCATION"}:Build.VERSION.SDK_INT>=29?new String[]{"android.permission.READ_EXTERNAL_STORAGE","android.permission.ACCESS_MEDIA_LOCATION"}:new String[]{"android.permission.READ_EXTERNAL_STORAGE"};}
 boolean allowed(){for(String p:permissions())if(checkSelfPermission(p)!=0)return false;return true;}
 void spaceDialog(){
  if(busy){toast("请等当前操作完成");return;}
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
  AlertDialog d=new Prompt(this).setTitle("释放空间").setView(sc).setNegativeButton("关闭",null).setPositiveButton("开始检查",null).create();
  spacePopup=d;d.setOnDismissListener(z->{if(spaceTask!=null)spaceTask.stopped=true;clearReview();spacePopup=null;});
  d.show();d.getButton(-1).setOnClickListener(e->{
   if(vault.token().isEmpty()){spaceStatus.setText("请先连接并配对电脑");return;}
   if(!allowed())requestPermissions(permissions(),82);else beginSpace();
  });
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
