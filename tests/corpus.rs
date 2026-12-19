//! Convert every `*/Cargo.yml` in the directory `CARGO_YML_CORPUS` and compare with the Cargo.toml next
//! to it, as data. Without the variable the test does nothing.
//!
//! `CARGO_YML_CORPUS=/data/doc/code cargo test --test corpus -- --nocapture`
//
use std::{ env, fs };



#[ test ]
//
fn corpus()
{
	let Ok( root ) = env::var( "CARGO_YML_CORPUS" )

	else
	{
		return;
	};


	let mut failed = 0;
	let mut total  = 0;
	let mut dirs: Vec<_> = fs::read_dir( &root ).expect( "read corpus dir" ).flatten().map( |e| e.path() ).collect();

	dirs.sort();


	for dir in dirs
	{
		let (yml, toml) = ( dir.join("Cargo.yml"), dir.join("Cargo.toml") );

		if !yml.is_file() || !toml.is_file() { continue; }

		total += 1;

		let yml_text  = fs::read_to_string( &yml  ).expect( "read Cargo.yml"  );
		let toml_text = fs::read_to_string( &toml ).expect( "read Cargo.toml" );


		let generated = match cargo_yml::generate( &yml_text )
		{
			Ok(g) => g,

			Err(e) =>
			{
				failed += 1;

				println!( "ERROR {}: {e}", yml.display() );
				continue;
			}
		};


		for w in &generated.warnings
		{
			println!( "warning {}:{}: {}", yml.display(), w.pos, w.msg );
		}


		let wanted: toml::Table = generated.toml.parse().expect( "parse generated" );


		let current: toml::Table = match toml_text.parse()
		{
			Ok(t) => t,

			Err(e) =>
			{
				println!( "SKIP {}: existing Cargo.toml doesn't parse: {e}", toml.display() );
				continue;
			}
		};


		if wanted != current
		{
			failed += 1;

			println!
			(
				"DIFF {}\n{}"  ,
				toml.display() ,
				cargo_yml::diff(&toml::to_string(&current).unwrap(), &toml::to_string(&wanted).unwrap()),
			);
		}
	}


	println!( "{total} manifests, {failed} differ" );

	assert_eq!( failed, 0 );
}
