//! Benchmarking setup for pallet-dpos
#![cfg(feature = "runtime-benchmarks")]
use super::*;

#[allow(unused)]
use crate::Pallet as Dpos;
use frame_benchmarking::v2::*;
use frame_system::RawOrigin;

#[benchmarks]
mod benchmarks {
	use super::*;

	#[benchmark]
	fn register_validator(
		b: Linear<1, { T::MaxFieldLength::get() }>,
		j: Linear<0, { T::MaxJudgements::get() - 1 }>,
	) {
		let target: T::AccountId = account("target", 0, 0);
		fund_account::<T>(&target);

		// Pre-condition: set up identity
		let identity_info = create_identity_info::<T>(b);
		let _ = Identity::<T>::set_identity(
			RawOrigin::Signed(target.clone()).into(),
			identity_info.display,
			identity_info.legal,
			identity_info.web,
			identity_info.email,
		);

		// Add existing judgements using the proper extrinsic
		for i in 0..j {
			let _ = Identity::<T>::provide_judgement_double_map(
				RawOrigin::Root.into(),
				i,
				target.clone(),
				1, // Reasonable
			);
		}

		let new_judgement_id = j; // This will be a new entry
		let judgement_type = 2u8; // KnownGood

		#[extrinsic_call]
		provide_judgement_double_map(
			RawOrigin::Root,
			new_judgement_id,
			target.clone(),
			judgement_type,
		);

		// Verify judgement was provided
		assert_eq!(
			JudgementsDoubleMap::<T>::get(&target, new_judgement_id),
			Some(Judgement::KnownGood)
		);
		// Verify other judgements still exist
		for i in 0..j {
			assert_eq!(JudgementsDoubleMap::<T>::get(&target, i), Some(Judgement::Reasonable));
		}
	}

	impl_benchmark_test_suite!(Dpos, crate::mock::new_test_ext(), crate::mock::Test);
}
