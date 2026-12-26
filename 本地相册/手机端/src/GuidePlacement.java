package org.shiguang.album;

/** Space for the scrollable guide card. All coordinates are in overlay pixels. */
final class GuidePlacement {
 final int left,top,width,height;
 final boolean highlight;
 private GuidePlacement(int x,int y,int w,int h,boolean show){
  left=x;top=y;width=w;height=h;highlight=show;
 }
 static GuidePlacement fit(int w,int h,int l,int t,int r,int b,
                           int edge,int gap,int minWidth,int minHeight){
  int x=Math.min(edge,w/4),y=Math.min(edge,h/4);
  int width=w-2*x,height=h-2*y;
  if(l>=0&&t>=0&&r<=w&&b<=h&&l<r&&t<b){
   int below=h-y-b-gap,above=t-y-gap;
   int left=l-x-gap,right=w-x-r-gap;
   boolean side=Math.max(left,right)>=minWidth;
   if(side&&(w>h||Math.max(above,below)<minHeight)){
    return new GuidePlacement(left>=right?x:r+gap,y,Math.max(left,right),height,true);
   }
   if(Math.max(above,below)>=minHeight){
    return new GuidePlacement(x,below>=above?b+gap:y,width,Math.max(above,below),true);
   }
  }
  // Empty library or too little room: never punch a hole behind the card.
  return new GuidePlacement(x,y,width,height,false);
 }
}
