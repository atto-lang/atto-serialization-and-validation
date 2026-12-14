; Abstract schema-specialized decoder field admission, 0..64 fields.
; Model only: ordinals must already be bound to exact decoded key identity.
; No claim about production lowering, allocator behavior, or arbitrary schemas.
(set-logic QF_BV)
(declare-const n (_ BitVec 64))
(declare-const ordinal (_ BitVec 64))
(declare-const witness (_ BitVec 64))
(declare-const seen (_ BitVec 64))
(define-fun zero () (_ BitVec 64) (_ bv0 64))
(define-fun one () (_ BitVec 64) (_ bv1 64))
(define-fun width () (_ BitVec 64) (_ bv64 64))
(define-fun allowed ((size (_ BitVec 64))) (_ BitVec 64)
  (ite (= size width) (bvnot zero) (bvsub (bvshl one size) one)))
(define-fun bit ((index (_ BitVec 64))) (_ BitVec 64) (bvshl one index))
(define-fun present ((mask (_ BitVec 64)) (index (_ BitVec 64))) Bool
  (distinct (bvand mask (bit index)) zero))
(define-fun invariant () Bool
  (and (bvule n width) (= (bvand seen (bvnot (allowed n))) zero)))
(define-fun admit () Bool (and (bvult ordinal n) (not (present seen ordinal))))
(define-fun next () (_ BitVec 64) (ite admit (bvor seen (bit ordinal)) seen))
(assert invariant)
; The admission guard implies a nonzero in-range bit and preserves the mask invariant.
(push)
(assert admit)
(assert (or (= (bit ordinal) zero) (distinct (bvand next (bvnot (allowed n))) zero)))
(check-sat)
(pop)
; Successful admission changes exactly the selected bit; no other ordinal changes.
(push)
(assert admit)
(assert (or (distinct (bvxor next seen) (bit ordinal))
  (and (bvult witness n) (distinct witness ordinal) (distinct (present seen witness) (present next witness)))))
(check-sat)
(pop)
; An already admitted ordinal cannot be admitted again.
(push)
(assert (and admit (not (present next ordinal))))
(check-sat)
(pop)
; Unknown fields or duplicates do not change the bitmap.
(push)
(assert (or (bvuge ordinal n) (present seen ordinal)))
(assert (or admit (distinct next seen)))
(check-sat)
(pop)
; Completion implies all required ordinals present.
(push)
(assert (= seen (allowed n)))
(assert (and (bvult witness n) (not (present seen witness))))
(check-sat)
(pop)
; An incomplete mask has at least one missing in-range bit; exhibit the missing bits.
(push)
(define-fun missing () (_ BitVec 64) (bvand (allowed n) (bvnot seen)))
(assert (distinct seen (allowed n)))
(assert (= missing zero))
(check-sat)
(pop)
; Mutation control: dropping duplicate check falsely admits an existing field.
(push)
(assert (and (bvult ordinal n) (present seen ordinal)))
(check-sat)
(pop)
; Mutation control: shifting a masked unknown ordinal can alias a valid field.
(push)
(assert (and (= n width) (bvuge ordinal n)))
(assert (present seen (bvand ordinal (_ bv63 64))))
(check-sat)
(pop)
