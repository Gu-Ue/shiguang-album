import os,subprocess,zipfile,secrets,shutil
from pathlib import Path
from bridge import HERE,STATE,identity,RELEASE
os.chdir(HERE)
java_home=os.environ.get('ALBUM_JAVA') or os.environ.get('JAVA_HOME')
if not java_home:raise SystemExit('请先设置 ALBUM_JAVA 或 JAVA_HOME')
jdk=Path(java_home)/'bin'
tools=Path(os.environ.get('ALBUM_ANDROID_TOOLS','tools')).resolve()
bt=Path(os.environ.get('ALBUM_BUILD_TOOLS',tools/'android-13'))
Path('build').mkdir(exist_ok=True)
# aapt2 on Windows needs an ASCII path for the platform archive.
lib='build/platform.jar'
shutil.copyfile(os.environ.get('ALBUM_PLATFORM_JAR',tools/'platform.jar'),lib)
RELEASE.mkdir(exist_ok=True)
def run(*args):
    subprocess.run([str(x) for x in args],check=True)
pin=identity()
Path('build/Pin.java').write_text('package org.shiguang.album; final class Pin {static final String VALUE="'+pin+'";}',encoding='ascii')
run(bt/'aapt2.exe','compile','--dir','res','-o','build/res.zip')
run(bt/'aapt2.exe','link','-I',lib,'--manifest','AndroidManifest.xml','-o','build/base.apk','build/res.zip')
out=Path('build/classes')
out.mkdir(exist_ok=True)
for f in out.rglob('*.class'): f.unlink()
run(jdk/'javac.exe','-encoding','UTF-8','-source','8','-target','8','-bootclasspath',str(bt/'core-lambda-stubs.jar')+';'+lib,'-d',out,*Path('src').glob('*.java'),'build/Pin.java')
with zipfile.ZipFile('build/code.jar','w') as z:
    for f in out.rglob('*.class'): z.write(f,f.relative_to(out))
run(jdk/'java.exe','-cp',bt/'lib/d8.jar','com.android.tools.r8.D8','--min-api','26','--lib',lib,'--output','build','build/code.jar')
with zipfile.ZipFile('build/base.apk','a') as z:z.write('build/classes.dex','classes.dex')
run(bt/'zipalign.exe','-f','4','build/base.apk','build/aligned.apk')
store=STATE/'android.p12'
pwd=STATE/'signing.txt'
if store.exists()!=pwd.exists():
    raise SystemExit('签名材料不完整，请在本机恢复原有签名文件。')
if not store.exists():
    pwd.write_text(secrets.token_hex(24),encoding='ascii')
    run(jdk/'keytool.exe','-genkeypair','-storetype','PKCS12','-keystore',store,'-alias','album','-keyalg','RSA','-keysize','3072','-validity','10000','-dname','CN=Shiguang Local','-storepass:file',pwd)
signer=[jdk/'java.exe','-jar',bt/'lib/apksigner.jar']
run(*signer,'sign','--ks',store,'--ks-pass','file:'+str(pwd),'--out','build/app.apk','build/aligned.apk')
run(*signer,'verify','--verbose','build/app.apk')
shutil.copyfile('build/app.apk',RELEASE/'时光相册.apk')
