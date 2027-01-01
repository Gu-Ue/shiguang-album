package org.shiguang.album;
import android.view.*;
import android.widget.*;
import android.os.Looper;
import android.graphics.Bitmap;
import org.json.JSONObject;
import org.robolectric.Shadows;
import java.time.Duration;
import java.util.ArrayList;
import java.util.concurrent.TimeUnit;
import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.Robolectric;
import org.robolectric.RobolectricTestRunner;
import org.robolectric.annotation.Config;
import org.robolectric.annotation.LooperMode;
import static org.junit.Assert.*;

@RunWith(RobolectricTestRunner.class)
@Config(sdk=33,manifest=Config.NONE,qualifiers="w320dp-h550dp-mdpi")
@LooperMode(LooperMode.Mode.PAUSED)
public class AssistantUiTest {
 void offline(int width,float scale) throws Exception {
  Main m=Robolectric.buildActivity(Main.class).create().get();
  m.jobs.submit(()->{}).get(5,TimeUnit.SECONDS);
  m.online=false;
  boolean hasEntry=false;
  for(int i=0;i<m.selectionTop.getChildCount();i++){
   View item=m.selectionTop.getChildAt(i);
   if(item instanceof android.widget.TextView&&"AI 选片".contentEquals(((android.widget.TextView)item).getText()))hasEntry=true;
  }
  assertTrue(hasEntry);
  AlbumAssistant a=new AlbumAssistant(m,"all",new ArrayList<>());
  a.show();
  a.input.setText("海边的日落");
  a.input.setTextSize(16*scale);
  a.body.measure(View.MeasureSpec.makeMeasureSpec(width,View.MeasureSpec.EXACTLY),View.MeasureSpec.makeMeasureSpec(550,View.MeasureSpec.EXACTLY));
  a.body.layout(0,0,width,550);
  assertTrue(a.send.getWidth()>46);
  assertTrue(a.scroller.getHeight()>40);
  assertTrue(a.status.getText().toString().contains("未连接"));
  a.send.performClick();
  assertFalse(a.busy);
  assertEquals(HomeSwipe.AI,m.deck.slot);
  assertEquals("AI",m.destination(HomeSwipe.AI).getContentDescription());
  assertSame(a.body,m.deck.pages[HomeSwipe.AI]);
  m.destination(1).performClick();m.destination(HomeSwipe.AI).performClick();
  assertSame(a,m.deck.assistant);
  assertEquals("海边的日落",a.input.getText().toString());
  assertEquals("推荐第 2 张",AlbumAssistant.formatted("推荐**第 2 张**").toString());
  m.deck.open(0);
  AlbumAssistant b=new AlbumAssistant(m,"all",new ArrayList<>());
  assertEquals("海边的日落",b.input.getText().toString());
  assertEquals("",new AlbumAssistant(m,"album",new ArrayList<>()).input.getText().toString());
  b.show();b.connect();assertEquals(0,b.sequence);m.deck.open(0);
 }
 @Test public void editAndStreamingKeepNextDraft(){
  Main m=Robolectric.buildActivity(Main.class).create().get();
  AlbumAssistant a=new AlbumAssistant(m,"all",new ArrayList<>());
  assertEquals(2,a.controls.getChildCount());
  TextView compose=(TextView)a.controls.getChildAt(1);
  assertEquals("新对话",compose.getTooltipText());assertEquals(0,compose.length());
  assertEquals(m.green,((Ui.Symbol)compose.getCompoundDrawablesRelative()[0]).p.getColor());
  assertTrue(compose.isClickable());
  a.input.setText("下一条");a.edit(0,"原问题");a.cancelEdit.performClick();
  assertEquals("下一条",a.input.getText().toString());
  a.edit(0,"原问题");a.outgoing="新问题";a.input.setText("");a.enabled(false);
  assertTrue(a.input.isEnabled());assertEquals(View.VISIBLE,a.stop.getVisibility());
  a.input.setText("新草稿");a.finishQuestion(true);a.enabled(true);
  assertEquals(-1,a.editing);assertEquals("新草稿",a.input.getText().toString());
  a.outgoing="未完成";a.input.setText("");a.finishQuestion(false);
  assertEquals("未完成",a.input.getText().toString());
 }
 private static android.widget.TextView label(View v,String s){
  if(v instanceof android.widget.TextView && s.contentEquals(((android.widget.TextView)v).getText()))return (android.widget.TextView)v;
  if(v instanceof android.view.ViewGroup){
   android.view.ViewGroup group=(android.view.ViewGroup)v;
   for(int i=0;i<group.getChildCount();i++){
    android.widget.TextView found=label(group.getChildAt(i),s);
    if(found!=null)return found;
   }
  }
  return null;
 }
 private static void measureHome(Main m,int w){
  m.root.measure(View.MeasureSpec.makeMeasureSpec(w,View.MeasureSpec.EXACTLY),View.MeasureSpec.makeMeasureSpec(820,View.MeasureSpec.EXACTLY));
  m.root.layout(0,0,w,820);
 }
 @Test @Config(qualifiers="w412dp-h820dp-mdpi") public void immersiveTimelineRespectsControls() throws Exception {
  Main m=Robolectric.buildActivity(Main.class).create().get();
  m.jobs.submit(()->{}).get(5,TimeUnit.SECONDS);
  org.robolectric.Shadows.shadowOf(android.os.Looper.getMainLooper()).idleFor(java.time.Duration.ofMillis(50));
  ArrayList<Vault.Item> items=new ArrayList<>();
  for(int i=1;i<=8;i++){
   Vault.Item item=new Vault.Item(new org.json.JSONObject().put("id",String.format("%024x",i))
     .put("tag",String.format("%032x",i)).put("version",String.format("%032x",i+1))
     .put("name","sample"+i+".jpg").put("size",64000+i).put("video",false)
     .put("date","2025-10-25 08:30:00").put("album","旅行"));
   items.add(item);
   m.cache.put(item.key(),android.graphics.Bitmap.createBitmap(100,100,android.graphics.Bitmap.Config.ARGB_8888));
  }
  m.vault.list=items;m.filter();measureHome(m,412);
  assertTrue(m.featuredGrid);assertEquals(m.dp(34),m.grid.getPaddingTop());
  int gridHeight=m.grid.getHeight();assertEquals(820-m.head.getHeight(),gridHeight);assertEquals(View.GONE,m.group.getVisibility());
  assertEquals("2025-10-25",m.adapter.rows.get(0).day);
  assertTrue(m.grid.getChildAt(0).getHeight()>1);
  assertEquals(2,m.adapter.rows.get(1).end);
  assertTrue(m.adapter.tileBounds(1,0).width()>=2*m.adapter.tileBounds(1,1).width());
  assertEquals(412-2*m.dp(12),m.adapter.tileBounds(1,1).right);
  assertEquals(m.grid.getWidth(),m.adapter.tileBounds(1,1).right);
  assertEquals(View.VISIBLE,m.coverFilter.getVisibility());assertEquals(View.GONE,m.colButton.getVisibility());
  m.note("正在上传 · 56%  已校验 3 项");measureHome(m,412);
  assertTrue(m.featuredGrid);assertTrue(m.photoHeader);
  assertEquals(gridHeight,m.grid.getHeight());
  assertEquals(56,((Motion.Task)m.progress).percent);
  assertEquals(0f,Motion.Task.separate(0),0f);
  assertEquals(1f,Motion.Task.separate(.36f),.001f);
  assertEquals(0f,Motion.Task.unfold(.36f),0f);
  assertEquals(0f,Motion.Task.separate(1),0f);
  assertEquals(1f,Motion.Task.unfold(1),0f);
  m.progress.performClick();measureHome(m,412);
  assertTrue(m.progress.getText().toString().contains("已校验 3 项"));
  assertTrue(m.featuredGrid);assertEquals(m.dp(34),m.grid.getPaddingTop());
  m.note("");measureHome(m,412);assertFalse(m.taskExpanded);
  m.coverSearch.performClick();measureHome(m,412);assertFalse(m.featuredGrid);assertTrue(m.grid.getPaddingTop()>0);
  m.hideSearch();measureHome(m,412);assertTrue(m.featuredGrid);
  m.startSelection(0);measureHome(m,412);assertFalse(m.featuredGrid);assertTrue(m.selection.active);
  m.stopSelection();measureHome(m,412);assertTrue(m.featuredGrid);
  m.areas=new JSONObject().put(items.get(0).tag,"山谷");
  for(int count:new int[]{2,3,4,5,6}){
   m.resizeGrid(count,0,0);measureHome(m,412);measureHome(m,412);
   assertTrue(m.photoHeader);assertEquals(count==3,m.featuredGrid);
   assertEquals(View.GONE,m.group.getVisibility());
   assertEquals("2025-10-25",m.adapter.rows.get(0).day);
   assertEquals("山谷",m.adapter.rows.get(0).area);
   assertTrue(m.grid.getChildAt(0).getHeight()>1);
  }
  for(int count:new int[]{8,10,12,16,20,8,3,8}){
   m.resizeGrid(count,0,-1);measureHome(m,412);measureHome(m,412);
   assertEquals(0,m.grid.getPaddingRight());
   assertEquals(0,m.grid.getPaddingLeft());
   assertEquals(m.grid.getWidth(),m.adapter.availableWidth());
   if(GridScale.compact(count))assertTrue(m.grid.getChildAt(0).getPaddingRight()>=m.dp(26));
   android.view.ViewGroup line=(android.view.ViewGroup)m.grid.getChildAt(1);
   assertEquals(0,line.getChildAt(0).getLeft());
   if(line.getChildCount()==count){
    assertEquals(m.grid.getWidth(),line.getChildAt(count-1).getRight());
   }
  }
  m.resizeGrid(4,0,0);
  for(int style:new int[]{Mosaic.GRID,Mosaic.MOSAIC,Mosaic.JUSTIFIED,Mosaic.WATERFALL}){
   m.changeLayout(style);measureHome(m,412);measureHome(m,412);
   assertTrue(m.photoHeader);assertFalse(m.featuredGrid);assertEquals(style,m.adapter.style);
   assertEquals(10,m.adapter.rows.get(0).day.length());
   assertTrue(m.grid.getPaddingTop()>0);assertTrue(m.gap(m.cols)>0);
   assertEquals(View.GONE,m.group.getVisibility());
   assertEquals(View.VISIBLE,m.coverSearch.getVisibility());
   assertEquals(View.VISIBLE,m.coverFilter.getVisibility());
   int y=m.grid.getChildAt(0).getTop(),h=m.grid.getHeight();
   m.note("继续上传 · 83%  已校验 3 项");measureHome(m,412);
   assertEquals(83,((Motion.Task)m.progress).percent);
   assertTrue(m.photoHeader);assertEquals(y,m.grid.getChildAt(0).getTop());
   assertEquals(h,m.grid.getHeight());
   android.graphics.Rect task=new android.graphics.Rect(),dock=new android.graphics.Rect();
   m.progress.getDrawingRect(task);m.filters.getDrawingRect(dock);
   ((android.view.ViewGroup)m.root).offsetDescendantRectToMyCoords(m.progress,task);
   ((android.view.ViewGroup)m.root).offsetDescendantRectToMyCoords(m.filters,dock);
   assertTrue(task+" touches "+dock,task.bottom<dock.top);
   m.progress.performClick();measureHome(m,412);
   assertTrue(m.photoHeader);assertEquals("山谷",m.adapter.rows.get(0).area);
   m.note("");measureHome(m,412);
   assertEquals(View.GONE,m.progress.getVisibility());
   assertEquals(y,m.grid.getChildAt(0).getTop());
  }
  measureHome(m,320);assertFalse(m.featuredGrid);
 }
 @Test @Config(qualifiers="w412dp-h820dp-mdpi") public void themeChangesKeepManagementDockStill(){
  Main m=Robolectric.buildActivity(Main.class).create().get();
  m.manage();
  measureHome(m,412);
  int top=m.filters.getTop(),bottom=m.filters.getBottom();
  for(String skin:new String[]{"经典","磨砂","极光"}){
   label(m.deck.pages[4],skin).performClick();
   for(Appearance mode:new Appearance[]{Appearance.LIGHT,Appearance.DARK,Appearance.SYSTEM}){
    m.switchSkin(mode);
    // Check immediately, before advancing the animation clock.
    measureHome(m,412);
    Motion.Dock dock=(Motion.Dock)m.filters;
    assertEquals(top,dock.getTop());assertEquals(bottom,dock.getBottom());
    assertEquals(0f,dock.getTranslationY(),0f);assertEquals(1f,dock.getAlpha(),0f);
    assertTrue(m.destination(4).isSelected());
    assertEquals(HomeSwipe.position(m.homePages,4),dock.position,0f);
    assertFalse(dock.slide.isStarted());
   }
  }
 }
 @Test public void frostRoundTrip(){
  Main m=Robolectric.buildActivity(Main.class).create().get();
  m.manage();
  Object grid=m.grid;
  label(m.deck.pages[4],"磨砂").performClick();
  assertTrue(m.frost);assertFalse(m.aurora);
  for(Appearance mode:new Appearance[]{Appearance.LIGHT,Appearance.DARK,Appearance.SYSTEM}){
   m.switchSkin(mode);
   assertTrue(m.frost);assertSame(grid,m.grid);assertEquals(4,m.deck.slot);
   assertTrue(m.root.getBackground() instanceof android.graphics.drawable.BitmapDrawable);
   android.graphics.Bitmap map=m.frostMap;
   for(int page:new int[]{0,1,2,HomeSwipe.AI,4}){
    m.deck.open(page);
    m.root.measure(View.MeasureSpec.makeMeasureSpec(320,1073741824),View.MeasureSpec.makeMeasureSpec(550,1073741824));
    m.root.layout(0,0,320,550);
    assertSame(map,m.frostMap);assertEquals(page,m.deck.slot);
    assertEquals(0,m.grid.getPaddingLeft());
    assertFalse(m.featuredGrid);
    assertTrue(m.filters.getElevation()>0);
   }
   assertTrue(label(m.deck.pages[4],"磨砂").isSelected());
  }
  Main again=Robolectric.buildActivity(Main.class).create().get();
  assertTrue(again.frost);
  label(m.deck.pages[4],"经典").performClick();
  assertFalse(m.frost);assertFalse(m.aurora);
  label(m.deck.pages[4],"极光").performClick();
  assertFalse(m.frost);assertTrue(m.aurora);
 }
 @Test public void small()throws Exception{offline(320,1.3f);}
 @Test @Config(qualifiers="w360dp-h640dp-night-mdpi") public void dark()throws Exception{offline(360,1);}
 @Test @Config(qualifiers="w412dp-h860dp-mdpi") public void large()throws Exception{offline(412,1.5f);}
 static void privacyIdle(long ms){Shadows.shadowOf(Looper.getMainLooper()).idleFor(Duration.ofMillis(ms));}
 static void privacyLayout(View v,int w,int h){
  v.measure(View.MeasureSpec.makeMeasureSpec(w,1073741824),View.MeasureSpec.makeMeasureSpec(h,1073741824));
  v.layout(0,0,w,h);
 }
 static Main privacyBoot()throws Exception{
  Main a=Robolectric.buildActivity(Main.class).create().get();
  assertNotNull(a.vault);a.jobs.submit(()->{}).get(5,java.util.concurrent.TimeUnit.SECONDS);privacyIdle(50);
  ArrayList<Vault.Item> rows=new ArrayList<>();
  for(int j=0;j<32;j++){
   Vault.Item item=new Vault.Item(new JSONObject().put("id",String.format("%024x",j+1)).put("tag",String.format("%032x",j+1)).put("version",String.format("%032x",j+2)).put("name",j==3?"Screenshot_test.png":"test"+j+".jpg").put("size",800000+j).put("video",j==2).put("date","2025-10-"+(25-j/8)+" 08:30:00").put("album",j==3?"Pictures/Screenshots":"旅行/海岸"));
   rows.add(item);
   a.cache.put(item.key(),Bitmap.createBitmap(240,160,Bitmap.Config.ARGB_8888));
  }
  a.vault.list=rows;a.filter();privacyLayout(a.root,412,820);return a;
 }
 @Test public void shieldSkipsSourceDrawingEvenDuringLateBind()throws Exception{
  Main m=privacyBoot();Vault.Item x=m.shown.get(0);m.docs.put(x.tag,1);
  int[] draws={0};
  android.graphics.drawable.ColorDrawable source=new android.graphics.drawable.ColorDrawable(0xffff00ff){
   @Override public void draw(android.graphics.Canvas c){draws[0]++;super.draw(c);}
  };
  for(ImageView v:new ImageView[]{m.new Cover(false),m.new Cover(true),new Motion.PreviewImage(m),new Main.Thumbnail(m)}){
   m.guard(v,x);v.setImageDrawable(source);privacyLayout(v,121,117);
   android.graphics.Canvas c=new android.graphics.Canvas(Bitmap.createBitmap(130,130,Bitmap.Config.ARGB_8888));
   c.translate(.4f,.7f);c.scale(.89f,.89f);draws[0]=0;
   v.draw(c);assertEquals(0,draws[0]);
   m.guard(v,null);v.draw(c);assertTrue(draws[0]>0);
  }
 }
 @Test public void documentShieldFollowsCacheAndRecycle()throws Exception{
  Main a=privacyBoot();Vault.Item x=a.shown.get(0),other=a.shown.get(1);a.docs.put(x.tag,1);
  assertTrue(a.maskDocuments);a.refreshShields();
  FrameLayout cell=a.adapter.bindCell(0,null,125);
  ImageView iv=(ImageView)cell.getChildAt(0);
  assertTrue(iv.getForeground() instanceof Main.Shield);
  iv.setImageBitmap(a.cache.get(x.key()));assertTrue(iv.getForeground() instanceof Main.Shield);
  Switch toggle=a.privacySwitch();toggle.setChecked(false);
  assertNull(iv.getForeground());assertFalse(a.vault.pref.getBoolean("maskDocuments",true));
  toggle.setChecked(true);assertTrue(iv.getForeground() instanceof Main.Shield);
  a.adapter.bindCell(1,cell,125);assertNull(iv.getForeground());
  a.adapter.bindCell(0,cell,125);assertTrue(iv.getForeground() instanceof Main.Shield);
  assertFalse(a.shielded(other));
 }
 @Test public void denseAndFilmRespectPrivacy()throws Exception{
  Main a=privacyBoot();a.docs.put(a.shown.get(12).tag,1);
  Main.MiniTile mini=a.new MiniTile();mini.bind(12);assertTrue(mini.masked);mini.bind(11);assertFalse(mini.masked);
  a.show(12);privacyIdle(80);privacyLayout(a.viewer.getWindow().getDecorView(),412,820);
  a.filmButton.performClick();Main.FilmStrip strip=(Main.FilmStrip)a.film;strip.highlight();
  FrameLayout tile=(FrameLayout)strip.getChildAt(12-strip.start);
  assertTrue(tile.getChildAt(0).getForeground() instanceof Main.Shield);
  assertFalse(a.photo.getForeground() instanceof Main.Shield);
  a.privacySwitch().setChecked(false);strip.highlight();
  assertFalse(tile.getChildAt(0).getForeground() instanceof Main.Shield);
 }

 @Test public void previewBatchCountersAreReal()throws Exception{
  Main a=privacyBoot(); Motion.Queue panel=new Motion.Queue(a);
  panel.render(0,12);assertEquals("0%",panel.status.getText().toString());
  panel.render(16,96);assertEquals("17%",panel.status.getText().toString());
  assertEquals(96,panel.progress.getMax());assertEquals(16,panel.progress.getProgress());
  assertEquals("已完成",panel.albums.getText().toString());
  assertEquals("进行中",panel.previews.getText().toString());
  panel.render(999,1000);assertEquals("99%",panel.status.getText().toString());
  panel.render(68,68);assertEquals("100%",panel.status.getText().toString());
  assertEquals("正在核对",panel.previews.getText().toString());
  panel.reset();assertEquals("等待连接",panel.previews.getText().toString());
  panel.render(0,0);assertEquals(View.GONE,panel.getVisibility());
 }
 @Test public void comparisonRetainsPairAndChangesOnlyTheDivider()throws Exception{
  Main a=privacyBoot(); Enhancement e=new Enhancement(a,a.vault.list.get(0));
  Bitmap pair=Bitmap.createBitmap(600,200,Bitmap.Config.ARGB_8888);
  e.receive(new JSONObject().put("state","ready"),pair);assertEquals(.5f,e.photo.split,.001f);
  e.display(true);assertEquals(0f,e.photo.split,.001f);e.display(false);assertEquals(1f,e.photo.split,.001f);
  assertSame(pair,e.pair);
 }
 @Test public void toolScopeDoesNotIncludeImages()throws Exception{
  JSONObject chat=new JSONObject().put("sid","sample");
  JSONObject r=new JSONObject().put("chat",true).put("hasResults",true).put("ticket","ticket")
    .put("count",0).put("pictures",new org.json.JSONArray()).put("url","url").put("model","m");
  JSONObject result=new JSONObject().put("chat",chat).put("review",r).put("endpoint","url").put("model","m");
  String scope=AlbumAssistant.toolScope(result);assertFalse(scope.isEmpty());
  chat.put("sid","different");assertNotEquals(scope,AlbumAssistant.toolScope(result));
  r.put("count",1);assertTrue(AlbumAssistant.toolScope(result).isEmpty());
 }
}
