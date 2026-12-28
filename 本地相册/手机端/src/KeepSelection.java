package org.shiguang.album;
import java.util.*;
/** Session state only. No file or MediaStore access. */
final class KeepSelection {
 private final LinkedHashSet<String> selected=new LinkedHashSet<>();
 boolean active;
 private Set<String> saved;
 private boolean adding;
 void beginRange(String key){
  saved=new HashSet<>(selected);adding=!saved.contains(key);toggle(key);
 }
 interface Changed { void accept(String tag,int delta); }
 void range(int start,int from,int to,java.util.function.IntFunction<String> key){
  range(start,from,to,key,null);
 }
 void range(int start,int from,int to,java.util.function.IntFunction<String> key,Changed onChange){
  if(!active||saved==null)return;
  for(int i=Math.min(from,to);i<=Math.max(from,to);i++){
   String tag=key.apply(i);
   boolean inside=i>=Math.min(start,to)&&i<=Math.max(start,to);
   boolean add=inside?adding:saved.contains(tag);
   boolean changed=add?selected.add(tag):selected.remove(tag);
   if(changed&&onChange!=null)onChange.accept(tag,add?1:-1);
  }
 }
 void finishRange(boolean cancel){
  if(cancel&&saved!=null){selected.clear();selected.addAll(saved);}
  saved=null;
 }
 void begin(){selected.clear();active=true;}
 void end(){saved=null;active=false;selected.clear();}
 boolean has(String tag){return selected.contains(tag);}
 void toggle(String tag){if(active&&!selected.add(tag))selected.remove(tag);}
 int count(){return selected.size();}
 Iterable<String> tags(){return Collections.unmodifiableSet(selected);}
 void all(Collection<String> visible){
  if(!active)return;
  if(selected.containsAll(visible))selected.clear();
  else{selected.clear();selected.addAll(visible);}
 }
 List<String> changes(Set<String> kept,boolean add){
  List<String> out=new ArrayList<>();
  if(active)for(String tag:selected)if(kept.contains(tag)!=add)out.add(tag);
  return out;
 }
}
