package org.shiguang.album;
import java.util.*;
import static org.junit.Assert.*;
import org.junit.Test;

public class SelectionDeltaTest {
 @Test public void rangeCountsMatchRescanOnReverseJumpAndCancel(){
  Random r=new Random(20261228);
  for(int round=0;round<100;round++){
   int n=1+r.nextInt(256);
   KeepSelection state=new KeepSelection();
   state.begin();
   List<String> keys=new ArrayList<>();
   Set<String> starred=new HashSet<>();
   for(int j=0;j<n;j++){
    String k="p"+j;
    keys.add(k);
    if(r.nextBoolean())starred.add(k);
    if(r.nextBoolean())state.toggle(k);
   }
   Set<String> original=new HashSet<>();
   for(String k:state.tags())original.add(k);
   int start=r.nextInt(n),prev=start;
   boolean add=!original.contains(keys.get(start));
   state.beginRange(keys.get(start));
   int[] cnt={state.count(),0};
   for(String k:state.tags())if(starred.contains(k))cnt[1]++;
   for(int step=0;step<100;step++){
    int next=r.nextInt(n);
    state.range(start,prev,next,keys::get,(k,d)->{cnt[0]+=d;if(starred.contains(k))cnt[1]+=d;});
    int stars=0;
    for(int i=0;i<n;i++){
     String k=keys.get(i);
     boolean expected=(i>=Math.min(start,next)&&i<=Math.max(start,next))?add:original.contains(k);
     assertEquals(expected,state.has(k));
     if(expected&&starred.contains(k))stars++;
    }
    assertEquals(state.count(),cnt[0]);
    assertEquals(stars,cnt[1]);
    prev=next;
   }
   state.finishRange(true);
   for(String k:keys)assertEquals(original.contains(k),state.has(k));
  }
 }
}
