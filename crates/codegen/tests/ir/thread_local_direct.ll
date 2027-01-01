; Thread-local variables named without llvm.threadlocal.address, as clang
; names the guard of those with constructors: loaded, stored, in the middle
; of one, in a phi, as an integer, and by an atomic.
target triple = "arm64-apple-macosx14.0.0"
%p = type { i32, [3 x i32] }
@a = thread_local global i32 7
@b = internal thread_local global %p { i32 1, [3 x i32] [i32 2, i32 3, i32 4] }
@g = global i32 50

define i32 @step(i32 %n) {
entry:
  %v = load i32, ptr @a
  %w = add i32 %v, %n
  store i32 %w, ptr @a
  store i32 %w, ptr getelementptr inbounds (%p, ptr @b, i64 0, i32 1, i64 1)
  %c = icmp sgt i32 %n, 5
  br i1 %c, label %big, label %join

big:
  br label %join

join:
  %q = phi ptr [ @g, %entry ], [ getelementptr inbounds (%p, ptr @b, i64 0, i32 1, i64 1), %big ]
  %x = load i32, ptr %q
  %old = atomicrmw add ptr @a, i32 %x seq_cst
  %r = add i32 %old, %x
  ret i32 %r
}

define i64 @where() {
  ret i64 ptrtoint (ptr @a to i64)
}
