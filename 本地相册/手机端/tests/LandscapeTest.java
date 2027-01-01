package org.shiguang.album;
import static org.junit.Assert.*;
import static org.shiguang.album.DocumentSelectionTest.*;
import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.*;
import org.robolectric.annotation.*;
import android.view.*;
import android.widget.*;
@RunWith(RobolectricTestRunner.class)
@Config(sdk=33,manifest=Config.NONE,qualifiers="w800dp-h360dp-land-mdpi")
@LooperMode(LooperMode.Mode.PAUSED)
public class LandscapeTest{
 static Main start()throws Exception{
  Main a=boot();seedSelection(a,36);a.stopSelection();layout(a.root,800,360);return a;
 }
 @Test public void playerUsesWholeLandscapeAndPreservesSurface()throws Exception{
  Main a=start();a.show(2);
  a.play(a.sequence.get(2),new byte[0]);
  View screen=a.stage.getChildAt(0);
  for(int[] size:new int[][]{{800,360},{360,800},{720,320},{568,300}}){
   int w=size[0],h=size[1];
   layout(a.viewerBody,w,h);
   assertSame(screen,a.stage.getChildAt(0));
   assertEquals(w,screen.getWidth());assertEquals(w>h?h:h-194,screen.getHeight());
   assertTrue(a.timeline.getWidth()>100);
   if(w>=580)assertTrue(a.controls.getRight()<=a.viewerNav.getLeft());
   assertTrue(a.viewerBottom.getTop()>=a.viewerTop.getBottom());
   a.chrome(true,false);layout(a.viewerBody,w,h);
   assertEquals(w>h?h:h-194,screen.getHeight());a.chrome(false,false);
  }
  a.firstFrame.performClick();layout(a.viewerBody,720,320);
  assertNull(a.controls);assertEquals(2,a.at);assertEquals(0,a.stage.getPaddingTop());a.viewer.dismiss();
 }
 @Test public void pickerScrollsAndKeepsActions()throws Exception{
  Main a=start();a.columnPicker();PromptCard p=a.activeCard;
  for(int[] size:new int[][]{{720,320},{360,800},{720,180}}){
   layout(p,size[0],size[1]);assertTrue(p.scroll.getHeight()>=90);
   assertTrue(p.negative.getHeight()>=40);
   assertTrue(p.card.getBottom()<=size[1]);assertTrue(p.scroll.canScrollVertically(1));
  }
  p.dismiss();
 }
 @Test public void composerResizesWithoutLosingDraft()throws Exception{
  Main a=start();a.deck.restore(HomeSwipe.AI,-1);
  AlbumAssistant b=a.deck.assistant;b.input.setText("旅行照片");b.input.setSelection(2);
  for(int[] size:new int[][]{{800,360},{720,320},{720,180},{360,800},{800,360}}){
   layout(a.root,size[0],size[1]);
   assertTrue(b.input.getWidth()>=200);assertTrue(b.send.getWidth()>=44);
   assertTrue(b.scroller.getHeight()>=55);
   assertEquals("旅行照片",b.input.getText().toString());assertEquals(2,b.input.getSelectionStart());
   if(size[1]<260)assertEquals(0,a.dockInset);
   else assertTrue(a.dockInset>44);
  }
 }
 @Test public void landscapeZoomPreferenceDoesNotChangePortrait()throws Exception{
  Main a=start();assertTrue(a.wideGrid);
  a.vault.pref.edit().putInt("columns",3).remove("columnsWide").commit();
  assertEquals(6,a.preferredColumns());a.changeColumns(10,0);assertEquals(10,a.preferredColumns());
  assertEquals(3,a.vault.pref.getInt("columns",0));
  a.startSelection(2);a.show(2);a.previewHint(false);a.toggleFilm();
  layout(a.viewerBody,720,320);
  assertNotNull(a.viewerPick);assertTrue(a.viewerBottom.getTop()-a.viewerTop.getBottom()>60);
  assertTrue(a.viewerPick.getRight()<720);a.viewer.dismiss();
 }
 @Test public void comparisonPhotoRemainsVisibleOnRotation()throws Exception{
  Main a=start();Enhancement tool=new Enhancement(a,a.shown.get(0));tool.choices();
  View page=(View)tool.photo.getParent();
  for(int[] size:new int[][]{{720,320},{360,800},{800,360}}){
   layout(page,size[0],size[1]);assertTrue(tool.photo.getHeight()>230);assertTrue(tool.photo.getWidth()>=280);
   assertTrue(tool.modes.getHeight()>40);
  }
 }
 @Test @Config(qualifiers="w720dp-h320dp-land-mdpi") public void searchAndSelection()throws Exception{
  Main a=start();a.searchPanel();layout(a.root,720,320);assertTrue(a.search.getWidth()>=180);
  assertTrue(a.grid.getHeight()>100);
  a.startSelection(3);layout(a.root,720,320);
  assertTrue(a.selectionBottom.getBottom()<=320);assertEquals(1,a.selection.count());
  assertTrue(a.selectionBottom.getWidth()>=440);a.stopSelection();
 }
 @Test public void landscapeRetainsThePortraitPhotoHeader()throws Exception{
  Main a=start();
  for(int n:new int[]{3,5,8,16}){
   a.changeColumns(n,0);layout(a.root,720,320);
   assertTrue(a.photoHeader);assertFalse(a.featuredGrid);
   assertTrue(a.deck.timeline.getBackground() instanceof Main.HeaderPhotos);
   assertEquals(View.GONE,a.colButton.getVisibility());
   assertEquals(View.GONE,a.extra.getVisibility());
   assertEquals(View.VISIBLE,a.coverFilter.getVisibility());
   assertEquals(a.coverFilter.getLeft(),a.coverSearch.getRight());
   assertEquals(a.chooseButton.getLeft(),a.coverFilter.getRight());
  }
 }
 @Test public void keyboardLeavesRoomForResultsAndRestoresBars()throws Exception{
  Main a=start();a.searchPanel();layout(a.root,722,118);layout(a.root,722,118);
  assertTrue(a.compactSearch);assertEquals(0,a.head.getHeight());assertEquals(0,a.strip.getHeight());
  assertTrue(a.grid.getHeight()>=50);assertTrue(a.search.getWidth()>200);
  a.hideSearch();layout(a.root,722,320);assertTrue(a.photoHeader);assertTrue(a.head.getHeight()>=46);
  a.deck.restore(HomeSwipe.AI,-1);layout(a.root,722,118);layout(a.root,722,118);
  AlbumAssistant b=a.deck.assistant;
  assertTrue(b.scroller.getHeight()>46);assertTrue(b.send.getWidth()>=44);
  layout(a.root,722,320);assertEquals(View.VISIBLE,b.controls.getVisibility());
 }
}
