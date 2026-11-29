package boot.ring

class A(val next: B? = null)

class B(val next: C? = null)

class C(val next: D? = null)

class D(val next: E? = null)

class E(val next: F? = null)

class F(val next: G? = null)

class G(val next: H? = null)

class H(val next: A? = null)
