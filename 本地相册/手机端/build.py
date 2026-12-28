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
# A partial profile must never silently issue a replacement identity.
store=STATE/'android.p12'
pwd=STATE/'signing.txt'
if (RELEASE/'时光相册.apk').exists() and not all(p.is_file() for p in (store,pwd,STATE/'server.pem',STATE/'server.key')):
    raise ValueError("请先恢复原签名和配对证书，原安装包未修改")
if store.exists()!=pwd.exists():
    raise ValueError("签名资料不完整，请先恢复原签名")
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
run(jdk/'java.exe','-cp',bt/'lib/d8.jar','com.android.tools.r8.R8','--pg-conf','keep.pro','--release','--min-api','26','--lib',lib,'--output','build','build/code.jar')
with zipfile.ZipFile('build/base.apk','a') as z:z.write('build/classes.dex','classes.dex')
run(bt/'zipalign.exe','-f','4','build/base.apk','build/aligned.apk')
if not store.exists():
    pwd.write_text(secrets.token_hex(24),encoding='ascii')
    run(jdk/'keytool.exe','-genkeypair','-storetype','PKCS12','-keystore',store,'-alias','album','-keyalg','RSA','-keysize','3072','-validity','10000','-dname','CN=Shiguang Local','-storepass:file',pwd)
signer=[jdk/'java.exe','-jar',bt/'lib/apksigner.jar']
run(*signer,'sign','--ks',store,'--ks-pass','file:'+str(pwd),'--out','build/app.apk','build/aligned.apk')
run(*signer,'verify','--verbose','build/app.apk')
import app_release
old=RELEASE/app_release.APK
if old.exists():
    import re
    def signer_id(f):
        text=subprocess.check_output([*signer,'verify','--print-certs',f])
        ids=re.findall(rb'certificate SHA-256 digest: ([a-f0-9]+)',text)
        if len(ids)!=1:raise ValueError("无法核对应用签名")
        return ids[0]
    if signer_id(old)!=signer_id('build/app.apk'):
        raise ValueError("应用签名不一致，已保留原版本")
    # A power cut can leave metadata absent or stale. Always inspect the APK itself.
    import json
    def package_id(f):
        header=subprocess.check_output([bt/'aapt2.exe','dump','badging',f]).splitlines()[0]
        fields=dict(re.findall(r"(\w+)='([^']*)'",header.decode()))
        if fields.get('name')!=app_release.PACKAGE:
            raise ValueError("安装包名称不匹配，已保留原版本")
        return int(fields['versionCode'])
    previous=package_id(old)
    if (RELEASE/app_release.META).exists():
        prev=json.loads((RELEASE/app_release.META).read_bytes())
        app_release.validate(prev,pin)
        previous=max(previous,prev['code'])
    if package_id('build/app.apk')<previous:
        raise ValueError("旧版本不能覆盖已发布的安装包")
app_release.publish(RELEASE, Path('AndroidManifest.xml'), Path('build/app.apk'), pin)
