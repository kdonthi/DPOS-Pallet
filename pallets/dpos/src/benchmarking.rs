//! Benchmarking setup for pallet-dpos

#![cfg(feature = "runtime-benchmarks")]
use super::*;

use crate::Pallet as Dpos;
use frame_benchmarking::v2::*;
use frame_support::traits::{fungible::Mutate, Get};
use frame_system::RawOrigin;

fn fund_account<T: Config>(account: &T::AccountId, amount: u32) {
	let balance: BalanceOf<T> = amount.into();
	let _ = T::NativeBalance::mint_into(account, balance);
}

#[benchmarks]
mod benchmarks {
	use super::*;

	#[benchmark]
	fn force_report_new_validators(
		v: Linear<1, { T::MaxValidators::get() - 1 }>,
	) {
		let mut new_set = Vec::new();
		for i in 0..v {
			let validator: T::AccountId = account("validator", i, 0);
			new_set.push(validator);
		}

		#[extrinsic_call]
		force_report_new_validators(RawOrigin::Root, new_set.clone());

		assert_eq!(new_set.len(), v as usize);
	}

	#[benchmark]
	fn register_validator() {
		let validator: T::AccountId = whitelisted_caller();
		fund_account::<T>(&validator, 100);

		#[extrinsic_call]
		register_validator(RawOrigin::Signed(validator.clone()));

		assert!(<ValidatorsToStake<T>>::contains_key(&validator));
	}

	#[benchmark]
	fn stake() {
		let delegator: T::AccountId = whitelisted_caller();
		let stake_amount: BalanceOf<T> = 500u32.into();
		fund_account::<T>(&delegator, 1000);

		#[extrinsic_call]
		stake(RawOrigin::Signed(delegator.clone()), stake_amount);

		assert!(<DelegatorsToStake<T>>::contains_key(&delegator));
		assert_eq!(<DelegatorsToStake<T>>::get(&delegator).unwrap(), stake_amount);
	}

	#[benchmark]
	fn unstake() {
		let delegator: T::AccountId = whitelisted_caller();
		let stake_amount: BalanceOf<T> = 500u32.into();
		fund_account::<T>(&delegator, 1000);

		let _ = Dpos::<T>::stake(RawOrigin::Signed(delegator.clone()).into(), stake_amount);

		#[extrinsic_call]
		unstake(RawOrigin::Signed(delegator.clone()), stake_amount);

		assert!(!<DelegatorsToStake<T>>::contains_key(&delegator));
	}

	#[benchmark]
	fn vote(
		d: Linear<0, { T::MaxDelegatorsPerValidator::get() - 1 }>,
	) {
		let validator: T::AccountId = account("validator", 0, 0);
		fund_account::<T>(&validator, 100);
		let _ = Dpos::<T>::register_validator(RawOrigin::Signed(validator.clone()).into());
		
		// Add 'd' existing delegators to test worst-case BoundedVec insertion
		for i in 0..d {
			let delegator: T::AccountId = account("existing_delegator", i, 0);
			fund_account::<T>(&delegator, 1000);
			let stake_amt: BalanceOf<T> = 100u32.into();
			let _ = Dpos::<T>::stake(RawOrigin::Signed(delegator.clone()).into(), stake_amt);
			let _ = Dpos::<T>::vote(RawOrigin::Signed(delegator.clone()).into(), validator.clone());
		}
		
		let final_delegator: T::AccountId = whitelisted_caller();
		let stake_amount: BalanceOf<T> = 100u32.into();
		fund_account::<T>(&final_delegator, 1000);
		let _ = Dpos::<T>::stake(RawOrigin::Signed(final_delegator.clone()).into(), stake_amount);

		#[extrinsic_call]
		vote(RawOrigin::Signed(final_delegator.clone()), validator.clone());

		assert!(<DelegatorsToValidator<T>>::contains_key(&final_delegator));
		let delegators = <ValidatorDelegators<T>>::get(&validator).unwrap();
		assert_eq!(delegators.len(), (d + 1) as usize);
	}

	#[benchmark]  
	fn unvote(
		d: Linear<1, { T::MaxDelegatorsPerValidator::get() }>,
	) {
		let validator: T::AccountId = account("validator", 0, 0);
		fund_account::<T>(&validator, 1000);
		let _ = Dpos::<T>::register_validator(RawOrigin::Signed(validator.clone()).into());

		let mut delegators = Vec::new();
		for i in 0..d {
			let delegator: T::AccountId = account("delegator", i, 0);
			fund_account::<T>(&delegator, 1000);
			
			let stake_amt: BalanceOf<T> = 100u32.into();
			let _ = Dpos::<T>::stake(RawOrigin::Signed(delegator.clone()).into(), stake_amt);
			let _ = Dpos::<T>::vote(RawOrigin::Signed(delegator.clone()).into(), validator.clone());
			
			delegators.push(delegator);
		}

		// Target the last delegator for worst-case linear search
		let target_delegator = delegators.last().unwrap();

		#[extrinsic_call]
		unvote(RawOrigin::Signed(target_delegator.clone()));

		assert!(!<DelegatorsToValidator<T>>::contains_key(target_delegator));
	}

	impl_benchmark_test_suite!(Dpos, crate::mock::new_test_ext(), crate::mock::Test);
}