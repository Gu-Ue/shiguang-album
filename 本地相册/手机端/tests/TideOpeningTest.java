package org.shiguang.album;

import static org.junit.Assert.*;
import static org.shiguang.album.DocumentSelectionTest.*;
import android.content.Intent;
import android.graphics.*;
import android.view.*;
import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.*;
import org.robolectric.annotation.*;

@RunWith(RobolectricTestRunner.class)
@Config(sdk=33, manifest=Config.NONE, qualifiers="w412dp-h820dp-mdpi")
@LooperMode(LooperMode.Mode.PAUSED)
public class TideOpeningTest {
 @Test public void onlyNormalLaunchCanRunIntro(){
  assertFalse(TideOpening.launch(null,false));
  assertFalse(TideOpening.launch(new Intent("org.shiguang.album.SYNC"),false));
  assertFalse(TideOpening.launch(new Intent("org.shiguang.album.REVIEW"),false));
  assertFalse(TideOpening.launch(new Intent(Intent.ACTION_MAIN),true));
  assertEquals(Motion.enabled(),TideOpening.launch(new Intent(Intent.ACTION_MAIN),false));
 }
 @Test public void sceneFitsAllPalettesAndBothDirections()throws Exception{
  Main a=boot();
  for(boolean dark:new boolean[]{true,false})for(int skin=0;skin<3;skin++){
   a.getSharedPreferences(Main.LOOK,0).edit().putBoolean("frost",skin==2).putBoolean("aurora",skin==1).commit();
   a.appearance=dark?Appearance.DARK:Appearance.LIGHT;
   a.applySkin();assertEquals(dark,a.night);
   assertEquals(skin==2,a.frost);assertEquals(skin==1,a.aurora);
   TideOpening v=new TideOpening(a);
   for(int[] wh:new int[][]{{360,780},{800,360},{510,220},{240,320}}){
    int w=wh[0],h=wh[1];layout(v,w,h);
    float k=TideOpening.scale(w,h,1);
    assertTrue(w>300*k && h>204*k);
    Canvas canvas=new Canvas(Bitmap.createBitmap(w,h,Bitmap.Config.ARGB_8888));
    for(int ms:new int[]{0,300,640,810,1040,1380,1700})v.scene(canvas,ms);
   }
  }
 }
 @Test public void overlayDoesNotReplaceOrReparentHomeAndTapRemovesOnlyIt()throws Exception{
  Main a=boot();View grid=a.grid;View root=a.root;ViewParent parent=root.getParent();
  TideOpening v=a.opening=new TideOpening(a);
  a.addContentView(v,new ViewGroup.LayoutParams(-1,-1));
  layout(v,360,780);v.loaded();layout(v,780,360);v.performClick();
  assertNull(a.opening);assertNull(v.getParent());assertSame(grid,a.grid);
  assertSame(root.getParent(),parent);assertSame(root,a.root);
  v.loaded();v.dismiss(false);assertNull(a.opening);
 }
 @Test public void missingLibraryDoesNotTrapUser()throws Exception{
  // View.postDelayed only enters the looper after a real window attachment.
  org.robolectric.android.controller.ActivityController<Main> owner=Robolectric.buildActivity(Main.class).setup();
  Main a=owner.get();
  TideOpening v=a.opening=new TideOpening(a);
  a.addContentView(v,new ViewGroup.LayoutParams(-1,-1));
  assertTrue(v.isAttachedToWindow());
  idle(TideOpening.TIMEOUT_MS+100);
  assertNull(a.opening);
  owner.pause().stop().destroy();
 }
}
