package org.shiguang.album;
import android.app.*;
import android.view.*;
import android.widget.*;
import android.graphics.*;
import java.util.*;

final class Cleanup extends Dialog {
 final Main m;final Space t;
 String start="",end="";
 int kind;
 final List<Space.Entry> rows=new ArrayList<>();
 final Set<Space.Entry> picked=new HashSet<>();
 TextView left,right,type,total,next,summary;
 final ListView list;
 final Items adapter=new Items();
 Cleanup(Main a,Space task){
  super(a,a.albumTheme());
  m=a;t=task;
  LinearLayout root=m.row(true);m.pageSurface(root);m.pad(root,12,8);
  LinearLayout bar=m.row(false);root.addView(bar);
  TextView back=btn("",this::dismiss),rulesButton=btn("排除规则",this::rules);
  back.setContentDescription("返回");Ui.symbol(m,back,"back");
  TextView title=m.text("清理范围",18,m.fg,true);title.setGravity(Gravity.CENTER);
  int side=Math.round(rulesButton.getPaint().measureText("排除规则"))+m.dp(20);
  if(2*side+title.getPaint().measureText("清理范围")+m.dp(38)>m.getResources().getDisplayMetrics().widthPixels){
   rulesButton.setText("规则");rulesButton.setContentDescription("排除规则");
   side=Math.round(rulesButton.getPaint().measureText("规则"))+m.dp(22);
  }
  FrameLayout nav=new FrameLayout(m);
  nav.addView(back,new FrameLayout.LayoutParams(m.dp(44),m.dp(44),Gravity.START|Gravity.CENTER_VERTICAL));
  m.add(bar,nav,side,-2,0,1);m.add(bar,title,0,-2,1,1);m.add(bar,rulesButton,side,-2,0,1);
  // Scroll filters with the files so they cannot consume the whole list in landscape.
  LinearLayout filters=m.row(true);
  LinearLayout filterCard=Prompt.group(m,filters);
  LinearLayout dates=m.row(false);filterCard.addView(dates);
  m.pad(filterCard,6,6);filterCard.setBackground(m.fill(m.surface,16));
  left=btn("",()->date(true));right=btn("",()->date(false));
  for(TextView v:new TextView[]{left,right}){
   m.pad(v,4,9);
   float preferred=v.getTextSize(),dateWidth=v.getPaint().measureText("2025-12-31");
   v.addOnLayoutChangeListener((view,l,t,r,b,ol,ot,or,ob)->{
    if(r-l<=m.dp(8)||r-l==or-ol)return;
    float size=preferred*Math.min(1,(r-l-m.dp(9))/Math.max(1f,dateWidth));
    v.setTextSize(android.util.TypedValue.COMPLEX_UNIT_PX,Math.max(m.dp(13),size));
   });
   v.setMinimumHeight(m.lineHeight(46,15,18));
  }
  m.add(dates,left,0,-2,1,3);dates.addView(m.text("至",14,m.muted,false));m.add(dates,right,0,-2,1,3);
  LinearLayout tabs=m.row(false);filterCard.addView(tabs);
  type=btn("",()->new Prompt(m).setTitle("文件类别").setItems(kinds,(d,i)->{kind=i;refresh();}).show());
  boolean compact=m.getResources().getConfiguration().screenWidthDp<350*m.getResources().getConfiguration().fontScale;
  if(compact)filterCard.addView(type,1,new LinearLayout.LayoutParams(-1,-2));else m.add(tabs,type,0,-2,1,3);
  m.add(tabs,btn("重置",()->{start=end="";kind=0;refresh();}),compact?0:-2,-2,compact?1:0,3);
  m.add(tabs,btn("批量选择",this::batch),compact?0:-2,-2,compact?1:0,3);
  summary=m.text("",14,m.green,true);m.pad(summary,5,9);filters.addView(summary);
  list=new ListView(m);list.addHeaderView(filters,null,false);list.setAdapter(adapter);
  list.setDivider(null);list.setDividerHeight(0);
  m.add(root,list,-1,0,1,0);
  list.setOnItemClickListener((p,v,i,id)->{
   Space.Entry a1=(Space.Entry)p.getItemAtPosition(i);if(a1==null)return;
   if(!picked.remove(a1)){if(picked.size()>=2000){m.toast("每批最多 2,000 项");return;}picked.add(a1);}update();
  });
  list.setOnItemLongClickListener((p,v,i,id)->{
   Space.Entry a1=(Space.Entry)p.getItemAtPosition(i);if(a1==null)return true;
   new Prompt(m).setTitle("保留在手机上？").setMessage("此原件将从本次和后续清理中排除。可在底部「保留」里取消。")
   .setPositiveButton("保留",(d,w)->{android.content.SharedPreferences.Editor edit=m.vault.pref.edit();
    for(Vault.Item x:a1.copies)edit.putBoolean("keep."+x.tag,true);
    edit.apply();m.adapter.notifyDataSetChanged();picked.remove(a1);rows.removeIf(t::blocked);update();
   }).setNegativeButton("取消",null).show();return true;
  });
  LinearLayout bottom=m.row(false);m.pad(bottom,0,6);root.addView(bottom);
  total=m.text("",15,m.fg,true);m.add(bottom,total,0,-2,1,4);
  next=m.button("核对所选",true,()->{
   if(!t.choose(picked)){m.toast("请重新选择可清理项目");refresh();return;}
   m.review();
  });
  bottom.addView(next);setContentView(root);refresh();
 }
 final String[] kinds={"全部类型","仅照片","仅视频","仅截图"};
 TextView btn(String text,Runnable r){TextView v=m.button(text,false,r);m.pad(v,9,11);v.setMinimumHeight(m.dp(44));return v;}
 void date(boolean from){
  String old=from?start:end;
  Calendar c=Calendar.getInstance();
  if(!old.isEmpty())c.set(Integer.parseInt(old.substring(0,4)),Integer.parseInt(old.substring(5,7))-1,Integer.parseInt(old.substring(8)));
  DatePickerDialog d=new DatePickerDialog(m,(p,y,month,day)->{
   String key=String.format(Locale.ROOT,"%04d-%02d-%02d",y,month+1,day);
   if(from&&!end.isEmpty()&&key.compareTo(end)>0||!from&&!start.isEmpty()&&key.compareTo(start)<0){m.toast("开始日期不能晚于结束日期");return;}
   if(from)start=key;else end=key;refresh();
  },c.get(Calendar.YEAR),c.get(Calendar.MONTH),c.get(Calendar.DAY_OF_MONTH));
  d.setButton(-3,"不限",(dlg,i)->{if(from)start="";else end="";refresh();});d.show();
 }
 void rules(){
  new Prompt(m).setTitle("长期排除规则").setMessage("疑似证件、手动保留、未完成证件筛查的照片与系统收藏默认排除。可再指定始终保留的手机目录或格式。")
  .setPositiveButton("按目录",(d,i)->exclude(true)).setNeutralButton("按格式",(d,i)->exclude(false)).setNegativeButton("返回",null).show();
 }
 void exclude(boolean folder){
  String prefix=folder?"folder.":"ext.";
  Set<String> keys=new TreeSet<>();
  for(Space.Entry a:t.entries)keys.add(folder?a.folder:a.ext);
  for(String k:m.vault.pref.getAll().keySet())if(k.startsWith(prefix))keys.add(k.substring(prefix.length()));
  String[] vals=keys.toArray(new String[0]),labels=vals.clone();boolean[] checked=new boolean[vals.length];
  for(int i=0;i<vals.length;i++){checked[i]=m.vault.pref.getBoolean(prefix+vals[i],false);if(vals[i].isEmpty())labels[i]="未知目录";}
  new Prompt(m).setTitle("勾选要始终保留的"+(folder?"目录":"格式")).setMultiChoiceItems(labels,checked,(d,i,on)->checked[i]=on)
   .setPositiveButton("保存",(d,w)->{
    android.content.SharedPreferences.Editor e=m.vault.pref.edit();
    for(int i=0;i<vals.length;i++)if(checked[i])e.putBoolean(prefix+vals[i],true);else e.remove(prefix+vals[i]);
    e.apply();refresh();
   }).setNegativeButton("取消",null).show();
 }
 boolean includes(Space.Entry a){
  if(t.blocked(a)||a.day.compareTo(start)<0||(!end.isEmpty()&&a.day.compareTo(end)>0))return false;
  if(kind==3)return !a.video&&(a.folder+a.name).toLowerCase(Locale.ROOT).matches(".*(screenshot|截屏|截图).*");
  return kind==0||(kind==1&&!a.video)||(kind==2&&a.video);
 }
 void refresh(){
  left.setText(start.isEmpty()?"开始日期":start);right.setText(end.isEmpty()?"结束日期":end);type.setText(kinds[kind]);Ui.end(m,type,"down");
  picked.clear();rows.clear();for(Space.Entry a:t.candidates)if(includes(a))rows.add(a);
  list.setSelection(0);update();
 }
 void batch(){
  if(rows.isEmpty())return;
  new Prompt(m).setTitle("选择当前范围").setMessage("将勾选当前筛选的前 "+Math.min(2000,rows.size())+" 项。自动识别可能遗漏证件，请逐项核对。")
   .setPositiveButton("勾选",(d,i)->{picked.clear();picked.addAll(rows.subList(0,Math.min(rows.size(),2000)));update();})
   .setNeutralButton("清空选择",(d,i)->{picked.clear();update();}).setNegativeButton("取消",null).show();
 }
 void update(){
  long n=0;for(Space.Entry a:picked)n+=a.size;
  summary.setText(rows.isEmpty()?"此范围没有可选项目":rows.size()+" 项可选    长按保留原件");
  total.setText("已选 "+picked.size()+" 项"+(n>0?"\n"+amount(n):""));
  next.setEnabled(n>0);next.setAlpha(n>0?1f:.4f);adapter.notifyDataSetChanged();
 }
 String amount(long n){return n>=1000000000L?Space.gb(n):String.format(Locale.CHINA,"%.2f MB",n/1e6);}
 class Items extends BaseAdapter{
  public int getCount(){return rows.size();}
  public Object getItem(int i){return rows.get(i);}
  public long getItemId(int i){return i;}
  public View getView(int i,View old,ViewGroup parent){
   LinearLayout line=(LinearLayout)old;
   if(line==null){
    line=m.row(false);m.pad(line,3,7);
    ImageView iv=new Main.Thumbnail(m);iv.setScaleType(ImageView.ScaleType.CENTER_CROP);iv.setBackground(m.fill(m.placeholder,12));iv.setClipToOutline(true);m.add(line,iv,m.dp(68),m.dp(68),0,2);
    LinearLayout mid=m.row(true);m.add(line,mid,0,-2,1,6);
    TextView name=m.text("",15,m.fg,true);name.setSingleLine();name.setEllipsize(android.text.TextUtils.TruncateAt.MIDDLE);mid.addView(name);
    TextView meta=m.text("",14,m.muted,false);mid.addView(meta);
    m.add(line,m.text("",23,m.green,true),-2,-2,0,4);
   }
   Space.Entry a=rows.get(i);Vault.Item x=a.item;ImageView iv=(ImageView)line.getChildAt(0);iv.setTag(x.key());
   m.guard(iv,x);iv.setImageBitmap(m.fallback(x.key()));
   m.requestPreview(x,false,()->isShowing()&&x.key().equals(iv.getTag()),iv::setImageBitmap);
   LinearLayout mid=(LinearLayout)line.getChildAt(1);
   ((TextView)mid.getChildAt(0)).setText(a.name);
   ((TextView)mid.getChildAt(1)).setText(a.day+"    "+(a.video?"视频":"照片")+"\n"+amount(a.size));
   boolean on=picked.contains(a);((TextView)line.getChildAt(2)).setText(on?"✓":"○");
   line.setBackgroundColor(on?m.pale:m.bg);return line;
  }
 }
}
