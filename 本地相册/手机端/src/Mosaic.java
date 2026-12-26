package org.shiguang.album;

import java.util.List;

/** One ListView item per band. The rectangles follow the original item order. */
final class Mosaic {
 private Mosaic(){}
 static final int MOSAIC=0,JUSTIFIED=1,WATERFALL=2,GRID=3;
 static final String[] LABELS={"大小拼贴","等高变宽","瀑布流","规则网格"};
 static int count(int style,int cols,int left){
  if(style==JUSTIFIED||style==GRID)return Math.min(cols,left);
  if(style==WATERFALL){
   // Balance the day across smaller ListView rows to bound cell creation per frame.
   int capacity=2*cols;
   int groups=(left+capacity-1)/capacity;
   return (left+groups-1)/groups;
  }
  if(cols==1)return 1;
  int n=Math.min(left,Math.max(3,2*cols-3));
  if(left==n+1&&n>3)n--;
  return n;
 }
 static float aspect(Vault.Item x){
  return x.width>0&&x.height>0?(float)x.width/x.height:1f;
 }
 static float weight(Vault.Item x){return Math.max(.72f,Math.min(1.8f,aspect(x)));}

 // Reuse the array when a list row is rebound or the window is resized.
 static final class Band {
  // Daily layouts have up to six columns. Overview rows use the existing MiniStrip.
  final int[] left=new int[18],top=new int[18],width=new int[18],height=new int[18];
  final int[] bottoms=new int[6];
  int size;
  float justified(Vault.Item item){return Math.max(.48f,Math.min(2.4f,aspect(item)));}
  void arrange(int style,List<Vault.Item> items,int start,int n,int cols,int available,int gap){
   if(style==JUSTIFIED){
    float sum=0;
    for(int i=0;i<n;i++)sum+=justified(items.get(start+i));
    int room=available-gap*(n-1);
    size=Math.round(Math.min(available*1.25f,room/sum))+gap;
    float position=0;
    for(int i=0;i<n;i++){
     left[i]=Math.round(position)+gap*i;top[i]=0;height[i]=size-gap;
     position+=room*justified(items.get(start+i))/sum;
     width[i]=Math.round(position)+gap*i-left[i];
    }
    return;
   }
   if(style==WATERFALL){
    java.util.Arrays.fill(bottoms,0);
    int cell=(available-gap*(cols-1))/cols;
    int used=Math.min(cols,n),tail=n-used,edge=0;
    size=0;
    for(int i=0;i<n;i++){
     if(i==tail){
      // Reserve one last tile for every occupied column, including the last
      // band of a day. Balance their natural heights around a common edge.
      float total=0;
      for(int j=0;j<used;j++){
       float ratio=Math.max(.55f,Math.min(1.9f,aspect(items.get(start+tail+j))));
       total+=bottoms[j]+cell/ratio;
      }
      edge=Math.max(size+Math.round(cell*.55f),Math.round(total/used))+gap;
     }
     int col=0;
     for(int k=1;k<used;k++)if(bottoms[k]<bottoms[col])col=k;
     left[i]=col*(available+gap)/cols;top[i]=bottoms[col];
     width[i]=(col+1)*(available+gap)/cols-left[i]-gap;
     float ratio=Math.max(.55f,Math.min(1.9f,aspect(items.get(start+i))));
     height[i]=i>=tail?edge-top[i]-gap:Math.round(width[i]/ratio);
     bottoms[col]=top[i]+height[i]+gap;
     size=Math.max(size,bottoms[col]);
    }
    return;
   }
   if(n<=2||n<cols){
    float sum=0;
    for(int i=0;i<n;i++)sum+=weight(items.get(start+i));
    float unit=(available-gap*(n-1))/sum;
    size=Math.round(Math.min(available*1.24f,unit))+gap;
    int x=0;
    for(int i=0;i<n;i++){
     left[i]=x;top[i]=0;height[i]=size-gap;
     width[i]=i==n-1?available-x:Math.round(weight(items.get(start+i))*unit);
     x+=width[i]+gap;
    }
    return;
   }
   int slots=(n+4)/2,pitch=available+gap;
   int step=Math.round(pitch*(cols==2?1.13f:.94f)/slots);
   boolean wide=n%2==0;
   int hero=0;
   double best=Double.POSITIVE_INFINITY;
   for(int i=0;i<slots-1;i++){
    if(wide&&i!=0&&i!=slots-2)continue;
    float ratio=aspect(items.get(start+i));
    double score=Math.abs(Math.log(ratio*step*slots/pitch));
    if(score<best||score==best&&start%2==1){hero=i;best=score;}
   }
   int col=0;
   for(int i=0;i<n;i++){
    if(i==slots-1)col=0;
    boolean lower=i>=slots-1;
    if(lower&&col==hero)col+=2;
    int span=i==hero||wide&&i==slots-1?2:1;
    left[i]=col*pitch/slots;
    top[i]=lower?step:0;
    col+=span;
    width[i]=col*pitch/slots-left[i]-gap;
    height[i]=(i==hero?2:1)*step-gap;
   }
   size=2*step;
  }
 }
}
