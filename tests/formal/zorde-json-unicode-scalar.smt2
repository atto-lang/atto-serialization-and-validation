; Arithmetic model of JSON hex escape accumulation and UTF-16 surrogate pairs.
; Source correspondence: src/json/json.ores hex_value/read_hex4/parse_string.
; No lexer, allocator, or compiled guest refinement is claimed.
(set-logic QF_LIA)
(declare-const b Int)
(declare-const h Int)
(declare-const l Int)
(declare-const cp Int)
(declare-const a Int)
(declare-const d Int)
(declare-const i Int)
(define-fun nibble ((x Int)) Int
  (ite (and (<= 48 x) (<= x 57)) (- x 48)
    (ite (and (<= 65 x) (<= x 70)) (+ 10 (- x 65))
      (ite (and (<= 97 x) (<= x 102)) (+ 10 (- x 97)) (- 1)))))
(define-fun allowed ((x Int)) Bool
  (or (and (<= 48 x) (<= x 57)) (and (<= 65 x) (<= x 70)) (and (<= 97 x) (<= x 102))))
(define-fun pair ((x Int) (y Int)) Bool
  (and (<= 55296 x) (<= x 56319) (<= 56320 y) (<= y 57343)))
(define-fun scalar ((x Int) (y Int)) Int (+ 65536 (* (- x 55296) 1024) (- y 56320)))
(define-fun high ((x Int)) Int (+ 55296 (div (- x 65536) 1024)))
(define-fun low ((x Int)) Int (+ 56320 (mod (- x 65536) 1024)))
; Hex admission is exactly the three ASCII ranges and produces a nibble.
(push)
(assert (or (distinct (allowed b) (>= (nibble b) 0)) (> (nibble b) 15)))
(check-sat)
(pop)
; The nonempty prefix accumulation bounds for four hexadecimal digits.
(push)
(assert (and (<= 0 i) (< i 4) (<= 0 d) (<= d 15) (<= 0 a)
  (< a (ite (= i 0) 1 (ite (= i 1) 16 (ite (= i 2) 256 4096))))))
(assert (or (< (+ (* a 16) d) 0)
  (>= (+ (* a 16) d) (ite (= i 0) 16 (ite (= i 1) 256 (ite (= i 2) 4096 65536))))))
(check-sat)
(pop)
; All admitted surrogate pairs produce a supplementary Unicode scalar.
(push)
(assert (pair h l))
(assert (or (< (scalar h l) 65536) (> (scalar h l) 1114111)))
(check-sat)
(pop)
; Decoding then reconstructing the pair preserves both code units.
(push)
(assert (pair h l))
(assert (or (distinct h (high (scalar h l))) (distinct l (low (scalar h l)))))
(check-sat)
(pop)
; Every supplementary scalar has an admitted pair and roundtrips exactly.
(push)
(assert (and (<= 65536 cp) (<= cp 1114111)))
(assert (or (not (pair (high cp) (low cp))) (distinct cp (scalar (high cp) (low cp)))))
(check-sat)
(pop)
; No non-ASCII byte can be admitted as a hex digit.
(push)
(assert (>= b 128))
(assert (>= (nibble b) 0))
(check-sat)
(pop)
; Defect control: wrong pair multiplier 1023 loses the roundtrip invariant.
(push)
(assert (pair h l))
(define-fun mutant () Int (+ 65536 (* (- h 55296) 1023) (- l 56320)))
(assert (or (distinct h (high mutant)) (distinct l (low mutant))))
(check-sat)
(pop)
; Defect control: a missing low-surrogate upper bound admits non-scalars.
(push)
(assert (and (<= 55296 h) (<= h 56319) (<= 56320 l) (<= l 65535)))
(assert (> (scalar h l) 1114111))
(check-sat)
(pop)
