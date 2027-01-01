; A frame of slots of scalable values (the vectors kept over the calls) and
; one aligned to more than the stack pointer is, with an argument on the
; stack.
target triple = "aarch64-unknown-linux-gnu"
declare i64 @see(ptr, i32)
declare i64 @llvm.vector.reduce.add.nxv2i64(<vscale x 2 x i64>)
define i64 @sv(i64 %a, i64 %b, i64 %c, i64 %d, i64 %e, i64 %f, i64 %g, i64 %h, i64 %i) #0 {
  %x = alloca [4 x i64], align 128
  store i64 %i, ptr %x
  %x3 = getelementptr i8, ptr %x, i64 24
  store i64 %a, ptr %x3
  %ia = insertelement <vscale x 2 x i64> poison, i64 %a, i64 0
  %va = shufflevector <vscale x 2 x i64> %ia, <vscale x 2 x i64> poison, <vscale x 2 x i32> zeroinitializer
  %ib = insertelement <vscale x 2 x i64> poison, i64 %b, i64 0
  %vb = shufflevector <vscale x 2 x i64> %ib, <vscale x 2 x i64> poison, <vscale x 2 x i32> zeroinitializer
  %m = mul <vscale x 2 x i64> %va, %vb
  %s = call i64 @see(ptr %x, i32 128)
  %t = add <vscale x 2 x i64> %m, %vb
  %s2 = call i64 @see(ptr %x3, i32 8)
  %r = call i64 @llvm.vector.reduce.add.nxv2i64(<vscale x 2 x i64> %t)
  %r2 = call i64 @llvm.vector.reduce.add.nxv2i64(<vscale x 2 x i64> %m)
  %l = load i64, ptr %x3
  %q0 = add i64 %s, %s2
  %q1 = add i64 %q0, %r
  %q2 = mul i64 %r2, 7
  %q3 = add i64 %q1, %q2
  %q4 = mul i64 %i, 100
  %q5 = add i64 %q3, %q4
  %q6 = add i64 %q5, %l
  ret i64 %q6
}
attributes #0 = { "target-features"="+sve" }
