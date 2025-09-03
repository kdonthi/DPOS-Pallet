use crate::mock::AccountId;
use crate::{mock::*, *};
use frame_support::{assert_err, assert_ok};
use frame_support::__private::metadata::RuntimeMetadata;
use frame_support::traits::fungible::{Inspect, InspectHold, Mutate};
use log::{info, error};
use sp_io::logging;
// Test for adding validator
// Test for adding delegate
// 			releaseing stake
// Test for validator voting for delegate
// Test for checking rewards after it (what do rewards look like?)

// Test for whole flow

#[test]
fn add_validator() {
	new_test_ext().execute_with(|| {
		// Go past genesis block so events get deposited
		System::set_block_number(1);

		for i in 0..MaxValidators::get() {
			assert_ok!(Dpos::register_validator(RuntimeOrigin::signed(
				i as AccountId
			)));
		}

		assert!(Dpos::register_validator(RuntimeOrigin::signed(MaxValidators::get() as AccountId)).is_err());
		// cannot
	});
}

// partial stake?
#[test]
fn stake() {
	new_test_ext().execute_with(|| {
		// Go past genesis block so events get deposited
		System::set_block_number(1);

		let account_id: AccountId = 0;
		let origin = instantiate_test_account(account_id);
		assert_ok!(Dpos::register_validator(origin.clone()));

		assert_ok!(Balances::mint_into(&account_id, 5));
		assert!(Dpos::stake(origin.clone(), 10).is_err());
		assert_eq!(Balances::balance_on_hold(&HoldReason::DposHold.into(), &account_id), 0);

		info!("{}", Balances::reserved_balance(&account_id));
		info!("{:?}", Balances::locks(&account_id));

		assert_ok!(Balances::mint_into(&account_id, 5));
		let b = Balances::balance(&account_id);
		assert_ok!(Dpos::stake(origin, 10));

		assert!(<DelegatorsRegistered<Test>>::contains_key(&account_id));
		assert_eq!(<DelegatorsRegistered<Test>>::get(&account_id).unwrap(), 10);
	});
}

fn instantiate_test_account(account_id: AccountId) -> RuntimeOrigin {
	Balances::mint_into(&account_id, 1).expect("minting min balance failed");
	RuntimeOrigin::signed(account_id)

}
#[test]
fn release_stake() {
	new_test_ext().execute_with(|| {
		// Go past genesis block so events get deposited
		System::set_block_number(1);

		let account_id: AccountId = 0;
		let origin = instantiate_test_account(account_id);
		assert_ok!(Dpos::register_validator(origin.clone()));

		assert_ok!(Balances::mint_into(&account_id, 5));
		assert_ok!(Dpos::stake(origin.clone(), 5));
		assert_eq!(Balances::balance_on_hold(&HoldReason::DposHold.into(), &account_id), 5);
		assert_eq!(<DelegatorsRegistered<Test>>::get(&account_id).unwrap(), 5);

		assert_ok!(Dpos::unstake(origin.clone(), 2));
		assert_eq!(Balances::balance_on_hold(&HoldReason::DposHold.into(), &account_id), 3);
		assert_eq!(<DelegatorsRegistered<Test>>::get(&account_id).unwrap(), 3);

		assert_ok!(Dpos::unstake(origin.clone(), 2));
		assert_eq!(Balances::balance_on_hold(&HoldReason::DposHold.into(), &account_id), 1);
		assert_eq!(<DelegatorsRegistered<Test>>::get(&account_id).unwrap(), 1);

		assert_ok!(Dpos::unstake(origin.clone(), 2));
		assert_eq!(Balances::balance_on_hold(&HoldReason::DposHold.into(), &account_id), 0);
		assert_eq!(<DelegatorsRegistered<Test>>::get(&account_id).unwrap(), 0);

		assert!(<DelegatorsRegistered<Test>>::contains_key(&account_id));
		assert_eq!(<DelegatorsRegistered<Test>>::get(&account_id).unwrap(), 0);
	});
}
