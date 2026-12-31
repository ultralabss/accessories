// LD_PRELOAD: hides AVX-512, AVX-VNNI and AMX so a server CPU behaves like an ordinary AVX2 laptop.
#define _GNU_SOURCE
#include <signal.h>
#include <stdio.h>
#include <string.h>
#include <sys/syscall.h>
#include <ucontext.h>
#include <unistd.h>
#define ARCH_SET_CPUID 0x1012
static long raw(long n,long a,long b){long r;__asm__ volatile("syscall":"=a"(r):"a"(n),"D"(a),"S"(b):"rcx","r11","memory");return r;}
static void h(int s,siginfo_t*i,void*v){
  ucontext_t*u=v; greg_t*g=u->uc_mcontext.gregs; unsigned char*p=(void*)g[REG_RIP];
  if(p[0]!=0x0f||p[1]!=0xa2){signal(SIGSEGV,SIG_DFL);return;}
  unsigned l=g[REG_RAX],c=g[REG_RCX],a,b,d,cc;
  raw(SYS_arch_prctl,ARCH_SET_CPUID,1);
  __asm__ volatile("cpuid":"=a"(a),"=b"(b),"=c"(cc),"=d"(d):"a"(l),"c"(c));
  raw(SYS_arch_prctl,ARCH_SET_CPUID,0);
  if(l==7&&c==0){ b&=~((1u<<16)|(1u<<17)|(1u<<21)|(1u<<28)|(1u<<30)|(1u<<31)); cc&=~((1u<<1)|(1u<<6)|(1u<<11)|(1u<<12)|(1u<<14)); d&=~((1u<<2)|(1u<<3)|(1u<<8)|(1u<<22)|(1u<<23)|(1u<<24)|(1u<<25)); }
  if(l==7&&c==1){ a&=~((1u<<4)|(1u<<5)|(1u<<21)); d=0; }
  g[REG_RAX]=a;g[REG_RBX]=b;g[REG_RCX]=cc;g[REG_RDX]=d;g[REG_RIP]+=2;
}
__attribute__((constructor)) static void init(void){
  struct sigaction s; memset(&s,0,sizeof s); s.sa_sigaction=h; s.sa_flags=SA_SIGINFO|SA_NODEFER; sigaction(SIGSEGV,&s,0);
  long r=raw(SYS_arch_prctl,ARCH_SET_CPUID,0); if(r) fprintf(stderr,"avx2only: CPUID faulting unavailable (%ld)\n",r);
}
